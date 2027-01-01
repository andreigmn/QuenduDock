use super::{command, execute, notify, which, SeqCst, CANCEL, R};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

pub fn directory(data: &Path) -> PathBuf {
    data.join("tools").join(format!(
        "{}-{}-1",
        std::env::consts::OS,
        std::env::consts::ARCH
    ))
}

pub fn missing(op: &str) -> Vec<&'static str> {
    let (media, online) = match op {
        "compress" => (true, false),
        "transcript" | "channel" => (false, true),
        "inspect" | "download" | "preview" | "frame" | "batch" | "init" | "clearHistory" => {
            (true, true)
        }
        _ => return vec![],
    };
    let mut list = Vec::new();
    if media && pair().is_none() {
        list.extend(["ffmpeg", "ffprobe"]);
    }
    if online {
        for name in ["yt-dlp", "deno"] {
            if which(name).is_none() {
                list.push(name);
            }
        }
    }
    list
}

pub fn executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}
pub fn pair() -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .filter(|d| d.is_absolute())
        .find(|d| executable(&d.join("ffmpeg")) && executable(&d.join("ffprobe")))
        .map(|d| d.join("ffmpeg"))
}

fn asset(name: &str, os: &str, arch: &str) -> R<(String, &'static str)> {
    let arm = match arch {
        "aarch64" => true,
        "x86_64" => false,
        _ => return Err("Unsupported processor.".into()),
    };
    let mac = match os {
        "macos" => true,
        "linux" => false,
        _ => return Err("Unsupported platform.".into()),
    };
    let (path, hash) = match name {
        "yt-dlp" => {
            let (file, hash) = if mac {
                (
                    "macos",
                    "1f5896e8d8f6a29c97ce1b9831923284cbe852d086a52b9d7286065e5bbed619",
                )
            } else if arm {
                (
                    "linux_aarch64",
                    "13bfe554bc33a4c476a57f95484ddc3003a67d57381002ce2193005b84cbb81a",
                )
            } else {
                (
                    "linux",
                    "57fb976d662123be366065e364f0f4a8924007c2988c7b1ca3b309201333cc7a",
                )
            };
            (
                format!("yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp_{file}"),
                hash,
            )
        }
        "deno" if mac => (
            format!("denoland/deno/releases/download/v2.9.10/deno-{arch}-apple-darwin.zip"),
            if arm {
                "ca251cc3a3e5372d6e3e45fe897f618b85b810996d23397d5c07c2581e7d0b85"
            } else {
                "23cf3f22b41bed39eb3b417f75420125241a6813f82d2e13c582b3d7da54f26c"
            },
        ),
        "ffmpeg" | "ffprobe" => {
            let platform = if mac { "darwin" } else { "linux" };
            let cpu = if arm { "arm64" } else { "x64" };
            let hash = match (mac, arm, name == "ffprobe") {
                (true, true, false) => {
                    "a90e3db6a3fd35f6074b013f948b1aa45b31c6375489d39e572bea3f18336584"
                }
                (true, true, true) => {
                    "bb2db6f5d8cef919da12fbf592119a987202a8c060a886f3cab091f9cab90b64"
                }
                (true, false, false) => {
                    "ebdddc936f61e14049a2d4b549a412b8a40deeff6540e58a9f2a2da9e6b18894"
                }
                (true, false, true) => {
                    "fa3add0ce901f7241abe0dfc0155d958fc834aca3f8ce61f87cc712ae669c1e0"
                }
                (false, true, false) => {
                    "6bb182d0d75d23028db82e9e4f723ca69b853d055698486e6984ddb2c06fb8ce"
                }
                (false, true, true) => {
                    "d17ae9b4c297d48e2521ba14e417bb0537c6ff77c584cdbcd6bb0d8d0307a2e8"
                }
                (false, false, false) => {
                    "e7e7fb30477f717e6f55f9180a70386c62677ef8a4d4d1a5d948f4098aa3eb99"
                }
                (false, false, true) => {
                    "4f231a1960d83e403d08f7971e271707bec278a9ae18e21b8b5b03186668450d"
                }
            };
            (
                format!(
                    "eugeneware/ffmpeg-static/releases/download/b6.1.1/{name}-{platform}-{cpu}"
                ),
                hash,
            )
        }
        _ => return Err(format!("Missing bundled {name}. Reinstall QuenduDock.")),
    };
    Ok((format!("https://github.com/{path}"), hash))
}

fn verify(path: &Path, expected: &str) -> R<()> {
    let mut hash = Sha256::new();
    let mut f = fs::File::open(path).map_err(err)?;
    io::copy(&mut f, &mut hash).map_err(err)?;
    if format!("{:x}", hash.finalize()) != expected {
        return Err("Download failed SHA-256 verification.".into());
    }
    Ok(())
}
fn err(e: io::Error) -> String {
    e.to_string()
}

fn install(dir: &Path, name: &str) -> R<()> {
    let (url, hash) = asset(name, std::env::consts::OS, std::env::consts::ARCH)?;
    let stage = tempfile::tempdir_in(dir).map_err(err)?;
    let bin = stage.path().join(name);
    let zip = stage.path().join("deno.zip");
    let file = if name == "deno" { &zip } else { &bin };
    let curl = which("curl").ok_or("Missing curl. Reinstall QuenduDock.")?;
    execute(
        command(&curl)
            .args([
                "-q",
                "-fsSL",
                "--proto",
                "=https",
                "--retry",
                "2",
                "--connect-timeout",
                "15",
                "--max-time",
                "600",
                "-o",
            ])
            .arg(file)
            .arg(url),
        |_| {},
    )?;
    verify(file, hash)?;
    if name == "deno" {
        execute(
            command(Path::new("/usr/bin/unzip"))
                .arg("-qq")
                .arg(file)
                .args(["deno", "-d"])
                .arg(stage.path()),
            |_| {},
        )?;
    }
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o700)).map_err(err)?;
    execute(
        command(&bin).arg(if name.starts_with("ff") {
            "-version"
        } else {
            "--version"
        }),
        |_| {},
    )?;
    if CANCEL.load(SeqCst) {
        return Err("Cancelled".into());
    }
    fs::rename(bin, dir.join(name)).map_err(err)
}

pub fn setup(dir: &Path, names: &[&str]) -> R<()> {
    fs::create_dir_all(dir).map_err(err)?;
    for name in names {
        notify(json!({"position":format!("Downloading and verifying {name}…")}));
        install(dir, name).map_err(|e| format!("Could not set up {name}. {e} Retry the task."))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_modified_file() {
        let f = tempfile::NamedTempFile::new().unwrap();
        let digest = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        verify(f.path(), digest).unwrap();
        fs::write(f.path(), b"x").unwrap();
        assert!(verify(f.path(), digest).is_err());
    }
    #[test]
    #[ignore = "Downloads verified native tools on desktop runners"]
    fn helper_install() {
        let dir = tempfile::tempdir().unwrap();
        let mut names = vec!["ffmpeg", "ffprobe", "yt-dlp"];
        if cfg!(target_os = "macos") {
            names.push("deno")
        }
        let data = dir.path().join("Application Support");
        let tools = directory(&data);
        std::os::unix::fs::symlink(which("curl").unwrap(), dir.path().join("curl")).unwrap();
        if cfg!(target_os = "linux") {
            // Stand in for bundled Deno during discovery. Packaging tests run real Deno.
            std::os::unix::fs::symlink("/bin/true", dir.path().join("deno")).unwrap();
        }
        std::env::set_var("QD_DATA", &data);
        std::env::set_var("PATH", std::env::join_paths([tools.as_path(), dir.path()]).unwrap());
        let request = json!({"op":"inspect","link":"invalid","dir":dir.path()});
        let prompt = crate::desktop_request(request.clone()).unwrap();
        assert!(!tools.exists());
        assert_eq!(
            prompt["confirmTools"]["approved"],
            json!(missing("inspect"))
        );
        assert_eq!(missing("compress"), ["ffmpeg", "ffprobe"]);
        assert!(missing("slides").is_empty());
        // Resume an approved request, then retry offline with cached helpers.
        // An invalid link stops the task before any media service is contacted.
        for req in [prompt["confirmTools"].clone(), request] {
            let error = crate::desktop_request(req).unwrap_err();
            assert!(error.starts_with("Use a YouTube"), "{error}");
            assert!(missing("inspect").is_empty());
            fs::remove_file(dir.path().join("curl")).ok();
        }
        let clip = dir.path().join("test.mp4");
        execute(
            command(&tools.join("ffmpeg"))
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=size=64x64",
                    "-frames:v",
                    "1",
                    "-c:v",
                    "libx264",
                ])
                .arg(&clip),
            |_| {},
        )
        .unwrap();
        execute(
            command(&tools.join("ffprobe"))
                .args(["-v", "error"])
                .arg(clip),
            |_| {},
        )
        .unwrap();
        for n in names {
            assert!(executable(&tools.join(n)))
        }

        assert!(missing("compress").is_empty());
        assert!(missing("slides").is_empty());
        assert!(which("yt-dlp").is_some());
        if cfg!(target_os = "macos") {
            assert!(missing("inspect").is_empty())
        }
    }
}
