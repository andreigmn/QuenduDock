static UI_EVENTS:std::sync::OnceLock<std::sync::mpsc::Sender<Value>>=std::sync::OnceLock::new();
fn notify(e:Event){
    if let Some(tx)=UI_EVENTS.get(){let _=tx.send(e);}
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
fn main(){
    let home=PathBuf::from(std::env::var_os("HOME").expect("home directory"));
    let mut paths=vec![PathBuf::from("/opt/homebrew/bin"),PathBuf::from("/usr/local/bin"),home.join(".local/bin")];
    paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).filter(|p|p.is_absolute()));
    if let Ok(p)=std::env::join_paths(paths){std::env::set_var("PATH",p)}
    let mut data=if cfg!(target_os="macos"){home.join("Library/Application Support/QuenduDock")}else{
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(||home.join(".config")).join("QuenduDock")
    };
    let scratch=tempfile::tempdir().expect("temporary folder");
    TMP.set(scratch.path().to_owned()).unwrap();
    let mut dest=home.join("Downloads");
    if cfg!(target_os="linux"){
        if let Ok(p)=Command::new("xdg-user-dir").arg("DOWNLOAD").output(){
            let d=PathBuf::from(String::from_utf8_lossy(&p.stdout).trim());
            if d.is_absolute()&&d!=home{dest=d;}
        }
    }
    if std::env::var_os("QD_SMOKE").is_some(){data=temp().join("settings");dest=temp();}
    std::env::set_var("QD_DATA",&data);
    let (send,receive)=std::sync::mpsc::channel();
    UI_EVENTS.set(send.clone()).unwrap();
    let engine=quendu_ui::Engine{
        task:run_request,cancel:|b|CANCEL.store(b,SeqCst),time,channel:transcripts::channel,valid:|s|url(s).is_some(),
        receive,send,temp:temp(),data,destination:dest.join("QuenduDock")
    };
    quendu_ui::launch(engine).expect("Could not start the desktop window");
}
