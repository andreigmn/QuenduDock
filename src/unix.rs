mod helpers;
static UI_EVENTS: std::sync::OnceLock<std::sync::mpsc::Sender<Value>> = std::sync::OnceLock::new();
fn notify(e: Event) {
    if let Some(tx) = UI_EVENTS.get() {
        let _ = tx.send(e);
    }
}
fn commit_file(src: &Path, dst: &Path) -> bool {
    // Same filesystem in the normal case. Portals and removable media may disallow links.
    if fs::hard_link(src, dst).is_ok() {
        return fs::remove_file(src).is_ok();
    }
    let Ok(mut input) = fs::File::open(src) else {
        return false;
    };
    let Ok(mut output) = fs::File::create_new(dst) else {
        return false;
    };
    if std::io::copy(&mut input, &mut output)
        .and_then(|_| output.sync_all())
        .is_err()
    {
        let _ = fs::remove_file(dst);
        return false;
    }
    fs::remove_file(src).is_ok()
}
fn which(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .filter(|d| d.is_absolute())
        .map(|d| d.join(name))
        .find(|p| helpers::executable(p))
}
impl Tools {
    fn locate(_video: bool, _local_only: bool) -> R<Self> {
        Ok(Self {
            yt: which("yt-dlp").unwrap_or("yt-dlp".into()),
            ff: helpers::pair().unwrap_or("ffmpeg".into()),
            node: which("deno").unwrap_or("deno".into()),
        })
    }
    fn youtube(&self) -> Command {
        let mut c = command(&self.yt);
        c.args([
            "--ignore-config",
            "--no-plugin-dirs",
            "--no-playlist",
            "--encoding",
            "utf-8",
            "--no-colors",
            "--socket-timeout",
            "20",
            "--retries",
            "3",
        ]);
        if self.node.is_absolute() {
            c.args(["--js-runtimes", &format!("deno:{}", self.node.display())]);
        }
        c
    }
}
fn desktop_request(mut v: Value) -> R<Value> {
    let op = v["op"].as_str().unwrap_or("");
    let cached = op == "transcript" && v["raw"].as_str().is_some_and(|s| !s.is_empty());
    if !cached && !matches!(op, "init" | "clearHistory") {
        let names = helpers::missing(op);
        if !names.is_empty() {
            if v["approved"] != json!(names) {
                v["approved"] = json!(names);
                return Ok(json!({"confirmTools":v}));
            }
            let data = PathBuf::from(std::env::var_os("QD_DATA").ok_or("Missing app data directory.")?);
            let result = helpers::setup(&helpers::directory(&data), &names);
            notify(json!({"missing":helpers::missing("init")}));
            result?;
            notify(json!({"position":"Tools ready. Continuing…"}));
        }
    }
    run_request(v)
}
fn run_request(v: Value) -> R<Value> {
    let base = PathBuf::from(v["dir"].as_str().ok_or("Select a folder.")?);
    if !base.is_absolute() {
        return Err("Use an absolute destination.".into());
    }
    let op = v["op"].as_str().unwrap_or("");
    match op {
        "init" | "clearHistory" => {
            if op == "clearHistory" && history_file().exists() {
                fs::remove_file(history_file()).map_err(|e| e.to_string())?;
            }
            let missing = helpers::missing(op);
            Ok(json!({"history":history(),"missing":missing}))
        }
        "jobs" => {
            if let Some(ch) = transcripts::channel(v["link"].as_str().unwrap_or("")) {
                let dir = transcripts::folder(&ch, &base);
                Ok(json!({"jobs":transcripts::unfinished(&dir),"folder":dir}))
            } else {
                Ok(json!({"jobs":[], "folder":null}))
            }
        }
        "compress" => {
            let src = PathBuf::from(v["source"].as_str().ok_or("Choose a video first.")?);
            compression::run(
                &src,
                &base,
                v["mb"].as_u64().unwrap_or(0),
                v["mode"].as_str().unwrap_or("balanced"),
            )
            .map(|message| json!({"message":message}))
        }
        "batch" | "inspect" | "download" | "preview" | "frame" | "slides" | "transcript"
        | "channel" => {
            fs::create_dir_all(&base).map_err(|e| e.to_string())?;
            task(v, base)
        }
        _ => Err("Unknown operation".into()),
    }
}
fn main() {
    let home = PathBuf::from(std::env::var_os("HOME").expect("home directory"));
    let mut paths = vec![
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
        home.join(".local/bin"),
    ];
    paths.extend(
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .filter(|p| p.is_absolute()),
    );

    let mut data = if cfg!(target_os = "macos") {
        home.join("Library/Application Support/QuenduDock")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".config"))
            .join("QuenduDock")
    };
    quendu_ui::updater::launch_cached(&data);
    let scratch = tempfile::tempdir().expect("temporary folder");
    TMP.set(scratch.path().to_owned()).unwrap();
    let mut dest = home.join("Downloads");
    if cfg!(target_os = "linux") {
        if let Ok(p) = Command::new("xdg-user-dir").arg("DOWNLOAD").output() {
            let d = PathBuf::from(String::from_utf8_lossy(&p.stdout).trim());
            if d.is_absolute() && d != home {
                dest = d;
            }
        }
    }
    if std::env::var_os("QD_SMOKE").is_some() {
        data = temp().join("settings");
        dest = temp();
    }
    paths.insert(0, helpers::directory(&data));
    std::env::set_var("PATH", std::env::join_paths(paths).expect("Invalid helper directory"));
    std::env::set_var("QD_DATA", &data);
    let (send, receive) = std::sync::mpsc::channel();
    UI_EVENTS.set(send.clone()).unwrap();
    let engine = quendu_ui::Engine {
        task: desktop_request,
        cancel: |b| CANCEL.store(b, SeqCst),
        time,
        channel: transcripts::channel,
        valid: |s| url(s).is_some(),
        receive,
        send,
        temp: temp(),
        data,
        destination: dest.join("QuenduDock"),
    };
    quendu_ui::launch(engine).expect("Could not start the desktop window");
}

#[cfg(test)]
mod native_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    // Run in a separate test process. Fixtures never contact a third party.
    #[test]
    #[ignore = "Uses a generated clip and local helper fixtures"]
    fn native_workflows() {
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path();
        TMP.set(base.to_owned()).unwrap();
        let dest = base.join("saved media");
        let yt = base.join("yt-dlp");
        let curl = base.join("curl");
        fs::write(&yt,r#"#!/bin/sh
set -eu
case " $* " in
 *" --write-subs "*) printf 'WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nHello world\n' > captions.en.vtt;;
 *" --skip-download "*) printf '%s\n' '{"title":"Fixture","duration":5,"live_status":"not_live"}' '[{"width":1280,"height":720,"vcodec":"h264"}]';;
 *) cp "$QD_VIDEO" source.mp4;;
esac
"#).unwrap();
        fs::write(&curl,r#"#!/bin/sh
set -eu
while [ "$1" != "-o" ]; do shift; done
case "$3" in
  */video/*) printf '%s' '<script id="__UNIVERSAL_DATA_FOR_REHYDRATION__">{"__DEFAULT_SCOPE__":{"webapp.video-detail":{"itemInfo":{"itemStruct":{"imagePost":{"images":[{"imageURL":{"urlList":["https://images.tiktokcdn.com/one"]}},{"imageURL":{"urlList":["https://images.tiktokcdn.com/two"]}}]}}}}}}</script>' > "$2";;
  */two) test -z "$QD_FAIL_SLIDE" || exit 1; cp "$QD_PHOTO" "$2";;
  *) cp "$QD_PHOTO" "$2";;
esac
printf '%s' "$3"
"#).unwrap();
        fs::write(
            base.join("photo.png"),
            include_bytes!("../assets/badge128.png"),
        )
        .unwrap();
        for path in [yt, curl] {
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap()
        }
        std::env::set_var("QD_PHOTO", base.join("photo.png"));
        std::env::set_var("QD_FAIL_SLIDE", "");
        std::env::set_var(
            "PATH",
            format!("{}:{}", base.display(), std::env::var("PATH").unwrap()),
        );
        let link = "https://youtu.be/abcdefghijk";
        let photo = "https://www.tiktok.com/@artist/photo/123456789012";
        let call = |mut v: Value| {
            v["dir"] = json!(dest);
            if v["link"].is_null() {
                v["link"] = json!(link)
            }
            run_request(v)
        };
        assert_eq!(
            call(json!({"op":"inspect"})).unwrap()["info"]["res"][0],
            720
        );
        assert_eq!(call(json!({"op":"preview"})).unwrap()["play"], true);
        assert!(base.join("preview.mp4").metadata().unwrap().len() > 1000);
        for format in ["mp4", "silent", "mp3"] {
            let v = call(
                json!({"op":"download","start":"0:01","end":"0:03","size":720,"format":format}),
            )
            .unwrap();
            assert!(v["message"].as_str().unwrap().starts_with("Saved"));
        }
        let batch = call(json!({"op":"batch","links":[link,"bad link"],"format":"mp3"})).unwrap();
        assert_eq!(batch["failed"], json!([2]));
        for ext in ["preview", "copy", "txt", "docx", "pdf", "md"] {
            let v = call(json!({"op":"transcript","ext":ext,"timed":false})).unwrap();
            assert_eq!(v["body"], "Hello world");
        }
        let slides = json!({"op":"slides","link":photo});
        call(slides.clone()).unwrap();
        let zip = dest.join("TikTok - 123456789012.zip");
        let mut archive = zip::ZipArchive::new(fs::File::open(&zip).unwrap()).unwrap();
        assert_eq!(archive.len(), 2);
        assert_eq!(archive.by_index(0).unwrap().name(), "001.png");
        assert_eq!(archive.by_index(1).unwrap().name(), "002.png");
        std::env::set_var("QD_FAIL_SLIDE", "yes");
        assert!(call(slides).is_err());
        assert_eq!(
            fs::read_dir(dest)
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension() == Some("zip".as_ref()))
                .count(),
            1
        );
    }
}
