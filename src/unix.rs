// The desktop process owns file dialogs. Commands arrive only on its private stdin.
use std::io::Write;
fn notify(e: Event) {
    let _ = writeln!(std::io::stdout().lock(), "{e}");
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
        .find(|p| p.is_file())
}
impl Tools {
    fn locate(_video: bool, _local_only: bool) -> R<Self> {
        Ok(Self {
            yt: which("yt-dlp").unwrap_or("yt-dlp".into()),
            ff: which("ffmpeg").unwrap_or("ffmpeg".into()),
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
            let missing: Vec<_> = ["ffmpeg", "ffprobe", "yt-dlp", "deno", "curl"]
                .into_iter()
                .filter(|n| which(n).is_none())
                .collect();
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
    let scratch = tempfile::tempdir().expect("temporary folder");
    TMP.set(scratch.path().to_owned()).unwrap();
    notify(json!({"temp":temp()}));
    let mut worker: Option<thread::JoinHandle<()>> = None;
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if v["op"] == "cancel" {
            CANCEL.store(true, SeqCst);
            continue;
        }
        if let Some(previous) = worker.take() {
            let _ = previous.join();
        }
        CANCEL.store(false, SeqCst);
        worker = Some(thread::spawn(move || {
            let mut out = run_request(v).unwrap_or_else(|e| json!({"error":e}));
            out["done"] = json!(true);
            notify(out);
        }));
    }
    CANCEL.store(true, SeqCst);
    if let Some(w) = worker {
        let _ = w.join();
    }
}
