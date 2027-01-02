use super::VERSION;
use ed25519_dalek::{Signature, VerifyingKey};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    env, fs, io,
    os::unix::{
        fs::{MetadataExt, PermissionsExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::Command,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const ROOT: &str = "https://github.com/andreigmn/QuenduDock/releases/download";
const KEY: &[u8; 32] = include_bytes!("update.pub");
type Version = [u32; 3];
fn parse(s: &str) -> Option<Version> {
    let [a, b, c]: [&str; 3] = s.split('.').collect::<Vec<_>>().try_into().ok()?;
    let v = [a.parse().ok()?, b.parse().ok()?, c.parse().ok()?];
    (format!("{}.{}.{}", v[0], v[1], v[2]) == s).then_some(v)
}
fn newest(list: &Value, name: &str) -> Option<Version> {
    list.as_array()?
        .iter()
        .filter_map(|r| {
            if r["draft"] != false {
                return None;
            }
            let v = parse(r["tag_name"].as_str()?.strip_prefix("desktop-v")?)?;
            let assets = r["assets"].as_array()?;
            [name, &format!("{name}.sig")]
                .iter()
                .all(|n| {
                    assets
                        .iter()
                        .any(|a| a["name"] == *n && a["state"] == "uploaded")
                })
                .then_some(v)
        })
        .filter(|v| *v > parse(VERSION).unwrap())
        .max()
}
fn fetch(url: &str, dst: &Path, limit: &str) -> Result<()> {
    let mut curl = Command::new(if cfg!(target_os = "macos") {
        PathBuf::from("/usr/bin/curl")
    } else if flat() {
        "/usr/bin/curl".into()
    } else {
        env::current_exe()?.with_file_name("curl")
    });
    if !curl
        .args([
            "-q",
            "-fsSL",
            "--proto",
            "=https",
            "--connect-timeout",
            "10",
            "--max-time",
            "180",
            "--max-filesize",
            limit,
            "-o",
        ])
        .arg(dst)
        .arg(url)
        .status()?
        .success()
    {
        return Err("GitHub download failed".into());
    }
    Ok(())
}
fn verify(key: &[u8; 32], dir: &Path, name: &str, ver: &str) -> Result<()> {
    let sig = Signature::from_slice(&fs::read(dir.join(format!("{name}.sig")))?)?;
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(dir.join(name))?, &mut hash)?;
    let msg = format!("QuenduDock desktop-v{ver} {name} {:x}", hash.finalize());
    VerifyingKey::from_bytes(key)?.verify_strict(msg.as_bytes(), &sig)?;
    Ok(())
}
fn flat() -> bool {
    env::var("FLATPAK_ID").as_deref() == Ok("com.quenduhub.QuenduDock")
}
fn filename() -> String {
    let arch = env::consts::ARCH;
    if cfg!(target_os = "macos") {
        format!(
            "QuenduDock-macOS-{}.zip",
            if arch == "aarch64" { "arm64" } else { arch }
        )
    } else if flat() {
        format!("QuenduDock-{arch}.bin")
    } else {
        format!("QuenduDock-{arch}.AppImage")
    }
}

// The immutable Flatpak launcher verifies the selected app on every launch.
// An updated executable skips this step. A broken cache falls back to /app.
pub fn launch_cached(data: &Path) {
    if !flat() || env::current_exe().ok().as_deref() != Some(Path::new("/app/bin/quendudock")) {
        return;
    }
    if let Some(path) = cached(data, KEY) {
        let err = Command::new(path).args(env::args_os().skip(1)).exec();
        eprintln!("Using bundled app: {err}");
    }
}
fn cached(data: &Path, key: &[u8; 32]) -> Option<PathBuf> {
    let root = data.join("updates");
    let (_, dir) = fs::read_dir(root)
        .ok()?
        .flatten()
        .filter_map(|e| Some((parse(e.file_name().to_str()?)?, e.path())))
        .filter(|(v, _)| *v > parse(VERSION).unwrap())
        .max_by_key(|x| x.0)?;
    let name = filename();
    verify(key, &dir, &name, dir.file_name()?.to_str()?).ok()?;
    Some(dir.join(name))
}

#[cfg(target_os = "macos")]
fn replace(package: &Path, target: &Path) -> Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let dir = package.parent().unwrap();
    if !Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(package)
        .arg(dir)
        .status()?
        .success()
    {
        return Err("Cannot unpack update".into());
    }
    let app = dir.join("QuenduDock.app");
    if !app.join("Contents/MacOS/QuenduDock").is_file()
        || !Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(&app)
            .status()?
            .success()
    {
        return Err("Invalid app bundle".into());
    }
    let a = CString::new(app.as_os_str().as_bytes())?;
    let b = CString::new(target.as_os_str().as_bytes())?;
    // Atomic swap keeps the original bundle in place on failure.
    if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } != 0 {
        return Err(io::Error::last_os_error().into());
    }
    Ok(())
}
#[cfg(target_os = "linux")]
fn replace(package: &Path, target: &Path) -> Result<()> {
    use std::io::Read;
    let mut header = [0; 11];
    fs::File::open(target)?.read_exact(&mut header)?;
    if &header[8..] != b"AI\x02" {
        return Err("Not an AppImage".into());
    }
    fs::set_permissions(package, fs::Permissions::from_mode(0o755))?;
    fs::rename(package, target)?;
    Ok(())
}
fn target() -> Result<PathBuf> {
    if cfg!(target_os = "macos") {
        let exe = env::current_exe()?;
        if exe.ends_with("Contents/MacOS/QuenduDock") {
            let app = exe.ancestors().nth(3).unwrap();
            if app.extension().is_some_and(|x| x == "app") {
                return Ok(app.into());
            }
        }
    } else if let Some(p) = env::var_os("APPIMAGE") {
        return Ok(fs::canonicalize(p)?);
    }
    Err("Open the installed .app or AppImage to update".into())
}
pub fn check(data: &Path) -> Result<String> {
    install(data, KEY, fetch, target)
}
fn install(
    data: &Path,
    key: &[u8; 32],
    download: impl Fn(&str, &Path, &str) -> Result<()>,
    destination: impl FnOnce() -> Result<PathBuf>,
) -> Result<String> {
    let name = filename();
    let tmp = tempfile::tempdir()?;
    let index = tmp.path().join("index");
    download(
        "https://api.github.com/repos/andreigmn/QuenduDock/releases?per_page=100",
        &index,
        "8000000",
    )?;
    let list: Value = serde_json::from_slice(&fs::read(index)?)?;
    let Some([a, b, c]) = newest(&list, &name) else {
        return Ok("No newer signed desktop release found.".into());
    };
    let ver = format!("{a}.{b}.{c}");
    let root = data.join("updates");
    fs::create_dir_all(&root)?;
    let lock = fs::File::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(root.join("lock"))?;
    lock.try_lock()?;
    let dst = if flat() {
        root.join(&ver)
    } else {
        destination()?
    };
    if flat() && verify(key, &dst, &name, &ver).is_ok() {
        return Ok(format!("Desktop {ver} is ready. Reopen to use it."));
    }
    let identity = fs::metadata(&dst).ok().map(|m| (m.dev(), m.ino()));
    let stage = tempfile::Builder::new()
        .prefix(".quendu-")
        .tempdir_in(dst.parent().unwrap())
        .map_err(|_| "Move QuenduDock to a writable folder to update")?;
    let dir = stage.path();
    let url = format!("{ROOT}/desktop-v{ver}/{name}");
    download(
        &format!("{url}.sig"),
        &dir.join(format!("{name}.sig")),
        "1024",
    )?;
    let file = dir.join(&name);
    download(&url, &file, "150000000")?;
    verify(key, dir, &name, &ver)?;
    if flat() {
        fs::set_permissions(file, fs::Permissions::from_mode(0o755))?;
        if dst.exists() {
            fs::rename(&dst, tempfile::tempdir_in(&root)?.path().join("invalid"))?
        }
        fs::rename(dir, &dst)?;
        for e in fs::read_dir(&root)?.flatten() {
            if parse(&e.file_name().to_string_lossy()).is_some_and(|v| v < [a, b, c]) {
                let _ = fs::remove_dir_all(e.path());
            }
        }
    } else {
        let current = fs::metadata(&dst)?;
        if identity != Some((current.dev(), current.ino())) {
            return Err("Installation changed during update".into());
        }
        replace(&file, &dst)?;
    }
    Ok(format!(
        "Desktop {ver} installed. Reopen QuenduDock to use it."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use serde_json::json;
    #[test]
    fn signed_target() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let d = tempfile::tempdir().unwrap();
        let name = filename();
        let msg = format!(
            "QuenduDock desktop-v1.2.3 {name} {:x}",
            Sha256::digest(b"ok")
        );
        fs::write(
            d.path().join(format!("{name}.sig")),
            key.sign(msg.as_bytes()).to_bytes(),
        )
        .unwrap();
        let file = d.path().join(&name);
        fs::write(&file, b"ok").unwrap();
        let public = key.verifying_key().to_bytes();
        assert!(verify(&public, d.path(), &name, "1.2.3").is_ok());
        assert!(verify(&public, d.path(), &name, "1.2.4").is_err());
        assert!(verify(KEY, d.path(), &name, "1.2.3").is_err());
        fs::write(file, b"bad").unwrap();
        assert!(verify(&public, d.path(), &name, "1.2.3").is_err());
    }
    #[test]
    fn releases() {
        let r = |tag: &str, draft: bool| json!({"tag_name":tag,"draft":draft,"assets":[{"name":"app","state":"uploaded"},{"name":"app.sig","state":"uploaded"}]});
        let list = json!([
            r("v99.0.0", false),
            r("desktop-v20.0.0", true),
            r("desktop-v12.0.0-beta", false),
            r("desktop-v9.10.0", false),
            r("desktop-v9.9.9", false)
        ]);
        assert_eq!(newest(&list, "app"), Some([9, 10, 0]));
        assert_eq!(newest(&list, "other"), None);
        assert_eq!(newest(&json!([r("desktop-v0.1.0", false)]), "app"), None);
    }
    #[test]
    #[ignore]
    fn swap_package() {
        let data = tempfile::tempdir().unwrap();
        let target = env::var_os("TEST_TARGET")
            .map(PathBuf::from)
            .unwrap_or_default();
        let file = PathBuf::from(env::var_os("TEST_PACKAGE").unwrap());
        let name = filename();
        let key = SigningKey::from_bytes(&[11; 32]);
        let public = key.verifying_key().to_bytes();
        let msg = format!(
            "QuenduDock desktop-v99.0.0 {name} {:x}",
            Sha256::digest(fs::read(&file).unwrap())
        );
        let index = json!([{"tag_name":"desktop-v99.0.0","draft":false,"assets":[{"name":name,"state":"uploaded"},{"name":format!("{name}.sig"),"state":"uploaded"}]}]);
        let download = |url: &str, dst: &Path, _: &str| -> Result<()> {
            if url.starts_with("https://api.github.com/") {
                fs::write(dst, index.to_string())?
            } else if url == format!("{ROOT}/desktop-v99.0.0/{name}.sig") {
                fs::write(dst, key.sign(msg.as_bytes()).to_bytes())?
            } else {
                assert_eq!(url, format!("{ROOT}/desktop-v99.0.0/{name}"));
                fs::copy(&file, dst)?;
            }
            Ok(())
        };
        let old = fs::metadata(&target).ok().map(|m| m.ino());
        let dest = || Ok(target.clone());
        assert!(install(data.path(), KEY, download, dest).is_err());
        assert_eq!(old, fs::metadata(&target).ok().map(|m| m.ino()));
        assert!(install(data.path(), &public, download, dest)
            .unwrap()
            .contains("installed"));
        if flat() {
            let path = cached(data.path(), &public).unwrap();
            assert!(cached(data.path(), KEY).is_none());
            assert!(Command::new(&path)
                .env("QD_SMOKE", "1")
                .status()
                .unwrap()
                .success());
            fs::write(&path, b"broken").unwrap();
            assert!(cached(data.path(), &public).is_none());
        } else {
            assert_ne!(old, Some(fs::metadata(target).unwrap().ino()));
        }
    }
}
