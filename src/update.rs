use crate::{command, wide, MoveFileWLocal};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        Mutex,
    },
    thread,
    time::Duration,
};
use windows_sys::Win32::Security::Cryptography::*;

const KEY: &str = include_str!("../update-key.txt");
static RESTART: AtomicBool = AtomicBool::new(false);
static READY: Mutex<Option<Vec<u8>>> = Mutex::new(None);
static ENABLED: AtomicBool = AtomicBool::new(false);
static STARTED: AtomicBool = AtomicBool::new(false);

fn decode<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != 2 * N || !s.is_ascii() {
        return None;
    }
    let mut bytes = [0; N];
    for (i, v) in bytes.iter_mut().enumerate() {
        *v = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?
    }
    Some(bytes)
}
fn verify(data: &[u8], signature: &[u8; 64]) -> bool {
    let Some(public) = decode::<72>(KEY.trim()) else {
        return false;
    };
    let digest = Sha256::digest(data);
    unsafe {
        let mut alg = null_mut();
        let mut key = null_mut();
        if BCryptOpenAlgorithmProvider(&mut alg, BCRYPT_ECDSA_P256_ALGORITHM, null(), 0) != 0 {
            return false;
        }
        let mut ok = false;
        if BCryptImportKeyPair(
            alg,
            null_mut(),
            BCRYPT_ECCPUBLIC_BLOB,
            &mut key,
            public.as_ptr(),
            72,
            0,
        ) == 0
        {
            ok = BCryptVerifySignature(key, null(), digest.as_ptr(), 32, signature.as_ptr(), 64, 0)
                == 0;
            BCryptDestroyKey(key);
        }
        BCryptCloseAlgorithmProvider(alg, 0);
        ok
    }
}
fn version(s: &str) -> Option<[u32; 3]> {
    let mut parts = s.split('.');
    let nums = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(nums)
}
fn rank(s: &str) -> Option<([u32; 3], bool, u32)> {
    let (base, beta) = match s.split_once("-beta.") {
        Some((base, n)) => (base, Some(n.parse::<u32>().ok()?)),
        None => (s, None),
    };
    Some((version(base)?, beta.is_none(), beta.unwrap_or(0)))
}
fn manifest(bytes: &[u8], installed: &str) -> Option<[u8; 32]> {
    let (data, sig) = std::str::from_utf8(bytes).ok()?.trim().split_once('\n')?;
    if !verify(data.as_bytes(), &decode(sig)?) {
        return None;
    }
    let (v, hash) = data.strip_prefix("QuenduDock-win64 ")?.split_once(' ')?;
    if rank(v)? <= rank(installed)? {
        return None;
    }
    decode(hash)
}
fn fetch(url: &str, limit: usize) -> Option<Vec<u8>> {
    let out = command(Path::new(r"C:\Windows\System32\curl.exe"))
        .args([
            "-q",
            "-fsSL",
            "--proto",
            "=https",
            "--connect-timeout",
            "8",
            "--max-time",
            "45",
            "--max-filesize",
            &limit.to_string(),
            url,
        ])
        .output()
        .ok()?;
    (out.status.success() && out.stdout.len() <= limit).then_some(out.stdout)
}
type Check<T> = Result<T, &'static str>;
fn candidate<'a>(list: &'a [serde_json::Value], installed: &str) -> Option<&'a str> {
    list.iter()
        .filter(|r| {
            r["draft"] == false && (r["prerelease"] == false || installed.contains("-beta."))
        })
        .filter_map(|r| r["tag_name"].as_str()?.strip_prefix('v'))
        .filter(|s| {
            s.bytes()
                .all(|b| b.is_ascii_digit() || b".-beta".contains(&b))
                && rank(s).is_some()
                && (installed.contains("-beta.") || !s.contains('-'))
        })
        .max_by_key(|s| rank(s))
}
fn download(installed: &str) -> Check<Option<Vec<u8>>> {
    let data = fetch(
        "https://api.github.com/repos/andreigmn/QuenduDock/releases?per_page=20",
        1024 * 1024,
    )
    .ok_or("Cannot reach GitHub. Try again later.")?;
    let list: Vec<serde_json::Value> =
        serde_json::from_slice(&data).map_err(|_| "Invalid GitHub response.")?;
    let v = candidate(&list, installed).ok_or("No compatible releases found.")?;
    if rank(v) <= rank(installed) {
        return Ok(None);
    }
    let url = format!("https://github.com/andreigmn/QuenduDock/releases/download/v{v}");
    let m = fetch(&format!("{url}/QuenduDock.update"), 1024)
        .ok_or("Signed update unavailable. Try again later.")?;
    let expected = manifest(&m, installed)
        .filter(|_| m.starts_with(format!("QuenduDock-win64 {v} ").as_bytes()))
        .ok_or("Update signature check failed.")?;
    let bytes = fetch(&format!("{url}/QuenduDock.exe"), 16 * 1024 * 1024)
        .ok_or("Could not download update. Try again.")?;
    if !bytes.starts_with(b"MZ") || Sha256::digest(&bytes)[..] != expected {
        return Err("Update file verification failed.");
    }
    Ok(Some(bytes))
}
static MANUAL: AtomicBool = AtomicBool::new(false);
static CHECKING: AtomicBool = AtomicBool::new(false);
pub fn check(manual: bool) {
    if CHECKING.swap(true, SeqCst) {
        return;
    }
    thread::spawn(move || {
        let result = download(env!("CARGO_PKG_VERSION"));
        let status = match result {
            Ok(Some(bytes)) => {
                if manual || (ENABLED.load(SeqCst) && enabled()) {
                    *READY.lock().unwrap() = Some(bytes);
                    MANUAL.store(manual, SeqCst);
                }
                "Verified update available."
            }
            Ok(None) => "You’re up to date.",
            Err(message) => message,
        };
        CHECKING.store(false, SeqCst);
        crate::notify(serde_json::json!({"ready":ready(),"checked":status}));
    });
}

fn pref() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"QuenduDock\disable-auto-update"))
}
pub fn enabled() -> bool {
    pref().is_some_and(|p| !p.exists())
}
pub fn ready() -> bool {
    (MANUAL.load(SeqCst) || (ENABLED.load(SeqCst) && enabled())) && READY.lock().unwrap().is_some()
}
pub fn request_restart() -> bool {
    let ok = ready();
    RESTART.store(ok, SeqCst);
    ok
}
pub fn start(on: bool) {
    ENABLED.store(on, SeqCst);
    if !on || STARTED.swap(true, SeqCst) {
        return;
    }
    thread::spawn(|| loop {
        if ENABLED.load(SeqCst) && enabled() && !ready() {
            check(false);
        }
        thread::sleep(Duration::from_secs(6 * 3600));
    });
}
pub fn preference(on: bool) -> io::Result<()> {
    let path = pref().ok_or(io::ErrorKind::NotFound)?;
    if !on {
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, b"disabled")?;
    } else if path.exists() {
        fs::remove_file(path)?;
    }
    start(on);
    Ok(())
}
fn move_new(a: &Path, b: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let w = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    if unsafe { MoveFileWLocal(w(a).as_ptr(), w(b).as_ptr()) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
fn install(exe: &Path, data: &[u8]) -> io::Result<()> {
    let tmp = exe.with_extension(format!("{}.partial", std::process::id()));
    let backup = exe.with_extension(format!("{}.previous", env!("CARGO_PKG_VERSION")));
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)?;
    let res = (|| {
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        move_new(exe, &backup)?;
        if let Err(e) = move_new(&tmp, exe) {
            let _ = move_new(&backup, exe);
            return Err(e);
        }
        Ok(())
    })();
    if res.is_err() {
        let _ = fs::remove_file(tmp);
    }
    res
}
// A 2.1 install replaces its executable in place. Migrate that name on normal exit.
fn migrate_legacy(exe: &Path) {
    if exe
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("ClipDock.exe"))
    {
        let _ = move_new(exe, &exe.with_file_name("QuenduDock.exe"));
    }
}
pub fn finish() {
    if let Ok(exe) = std::env::current_exe() {
        if RESTART.load(SeqCst) || (ENABLED.load(SeqCst) && enabled()) {
            if let Some(bytes) = READY.lock().unwrap().take() {
                if install(&exe, &bytes).is_ok() {
                    if RESTART.load(SeqCst) && std::process::Command::new(&exe).spawn().is_err() {
                        unsafe {
                            windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                                null_mut(),
                                wide("Update installed. Open QuenduDock again to continue.")
                                    .as_ptr(),
                                wide("QuenduDock").as_ptr(),
                                0,
                            );
                        }
                    }
                } else {
                    unsafe {
                        windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(null_mut(),wide("Could not install this update. Check that the folder is writable and no other copies are running.").as_ptr(),wide("QuenduDock").as_ptr(),0);
                    }
                }
            }
        }
        migrate_legacy(&exe);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_channels() {
        let list = serde_json::json!([{"tag_name":"v2.7.0-beta.2","draft":false,"prerelease":true},{"tag_name":"v2.6.1","draft":false,"prerelease":false}]);
        let list = list.as_array().unwrap();
        assert_eq!(candidate(list, "2.7.0-beta.1"), Some("2.7.0-beta.2"));
        assert_eq!(candidate(list, "2.6.1"), Some("2.6.1"));
        assert!(rank("2.7.0") > rank("2.7.0-beta.10"));
        assert!(rank("2.7.0-beta.10") > rank("2.7.0-beta.2"));
    }
    #[test]
    fn rejects_bad_signatures() {
        assert!(manifest(
            format!(
                "QuenduDock-win64 9.0.0 {}\n{}",
                "00".repeat(32),
                "00".repeat(64)
            )
            .as_bytes(),
            "2.0.0"
        )
        .is_none());
        assert!(version("2.10.0") > version("2.9.9"));
        assert!(version("2.2.0-beta").is_none());
    }
    #[test]
    fn migrate_only_old_name_without_overwriting() {
        let d = std::env::temp_dir().join(format!("qd-name-{}", std::process::id()));
        fs::create_dir(&d).unwrap();
        let old = d.join("ClipDock.exe");
        let new = d.join("QuenduDock.exe");
        fs::write(&old, b"original").unwrap();
        migrate_legacy(&old);
        assert_eq!(fs::read(&new).unwrap(), b"original");
        assert!(!old.exists());
        fs::write(&old, b"other").unwrap();
        migrate_legacy(&old);
        assert_eq!(fs::read(&new).unwrap(), b"original");
        assert!(old.exists());
        fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn swap_and_backup() {
        let d = std::env::temp_dir().join(format!("qd-test-{}", std::process::id()));
        fs::create_dir(&d).unwrap();
        let p = d.join("demo.exe");
        fs::write(&p, b"old").unwrap();
        install(&p, b"new").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"new");
        assert!(install(&p, b"next").is_err());
        assert_eq!(fs::read(&p).unwrap(), b"new");
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    #[ignore = "Run after signing with the local release key"]
    fn signed_release() {
        let mut m = fs::read("QuenduDock.update").unwrap();
        let digest = manifest(&m, "2.0.0").unwrap();
        assert_eq!(
            &Sha256::digest(fs::read("QuenduDock.exe").unwrap())[..],
            &digest
        );
        assert!(manifest(&m, env!("CARGO_PKG_VERSION")).is_none());
        m[17] = b'9';
        assert!(manifest(&m, "2.0.0").is_none());
    }
    #[test]
    #[ignore = "Requires a published release and internet access"]
    fn live_release() {
        assert!(download("2.0.0").unwrap().is_some())
    }
    #[test]
    fn replace_running_copy() {
        let exe = std::env::current_exe().unwrap();
        let d = std::env::temp_dir().join(format!("qd-live-{}", std::process::id()));
        fs::create_dir(&d).unwrap();
        let p = d.join("test-copy.exe");
        fs::copy(&exe, &p).unwrap();
        let ok = std::process::Command::new(&p)
            .args(["--exact", "update::tests::replace_child", "--ignored"])
            .env("QD_TEST_COPY", &p)
            .status()
            .unwrap();
        assert!(ok.success());
        assert_eq!(fs::read(&p).unwrap(), b"replacement");
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    #[ignore = "Only for the temporary test copy"]
    fn replace_child() {
        let p = std::env::current_exe().unwrap();
        assert_eq!(p.file_name().unwrap(), "test-copy.exe");
        assert_eq!(p, PathBuf::from(std::env::var_os("QD_TEST_COPY").unwrap()));
        install(&p, b"replacement").unwrap();
    }
}
