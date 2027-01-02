use serde_json::{json, Value};
fn tiktok(host: &str, path: &str) -> Option<String> {
    let path = path.split(['?', '#']).next()?.trim_end_matches('/');
    let parts = path.split('/').collect::<Vec<_>>();
    let short = |x: &str| {
        (4..=36).contains(&x.len())
            && x.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
    };
    match (host, parts.as_slice()) {
        ("vm.tiktok.com" | "vt.tiktok.com", [code]) if short(code) => {
            Some(format!("https://{host}/{code}/"))
        }
        ("www.tiktok.com" | "tiktok.com" | "m.tiktok.com", ["t", code]) if short(code) => {
            Some(format!("https://www.tiktok.com/t/{code}/"))
        }
        ("www.tiktok.com" | "tiktok.com" | "m.tiktok.com", [name, "video", id])
            if name.starts_with('@')
                && name.len() > 1
                && name[1..]
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
                && (10..=24).contains(&id.len())
                && id.bytes().all(|c| c.is_ascii_digit()) =>
        {
            Some(format!("https://www.tiktok.com/{name}/video/{id}"))
        }
        _ => None,
    }
}
thread_local! {
 static DIR:RefCell<PathBuf>=RefCell::default();
 static BUSY:Cell<bool>=Cell::new(false);
 static CLOSING:Cell<bool>=Cell::new(false);
}
static INFO: std::sync::Mutex<Option<Info>> = std::sync::Mutex::new(None);
static TMP: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
fn temp() -> PathBuf {
    TMP.get().unwrap().clone()
}
fn history_file() -> PathBuf {
    PathBuf::from(std::env::var_os(if cfg!(windows){"LOCALAPPDATA"}else{"QD_DATA"}).unwrap_or_default())
        .join(DATA_DIR).join("history.json")
}
fn history() -> Vec<PathBuf> {
    fs::read(history_file())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
fn remember(base: &Path, result: &str) {
    if let Some(name) = result.strip_prefix("Saved  •  ") {
        remember_path(base.join(name));
    }
}
fn remember_path(path: PathBuf) {
        if cfg!(test) { return; }
        let file = history_file();
        let mut list = history();

        list.retain(|p| p != &path);
        list.insert(0, path);
        list.truncate(100);
        let _ = fs::create_dir_all(file.parent().unwrap());
        if let Ok(bytes) = serde_json::to_vec(&list) {
            if fs::write(file, bytes).is_ok() { notify(json!({"history":list})); }
        }
}
fn batch(v: &Value, base: PathBuf) -> R<Value> {
    let links = v["links"]
        .as_array()
        .filter(|l| !l.is_empty() && l.len() <= 100)
        .ok_or("Enter 1–100 links.")?;
    let tools = Tools::find(true)?;
    let mut failed = Vec::new();
    for (index, link) in links.iter().enumerate() {
        if CANCEL.load(SeqCst) {
            return Err("Cancelled".into());
        }
        notify(json!({"position":format!("{} / {}",index+1,links.len())}));
        let item = (|| -> R<String> {
            let u = url(link.as_str().unwrap_or("")).ok_or("Invalid link")?;
            let i = tools.inspect(u)?;
            let size = *i.res.first().ok_or("No quality available")?;
            tools.save(Request {
                url: i.url,
                title: i.title,
                dir: base.clone(),
                size,
                start: 0,
                end: i.len,
                len: i.len,
                silent: v["format"] == "silent",
                mp3: v["format"] == "mp3",
            })
        })();
        match item {
            Ok(s) => remember(&base, &s),
            Err(_) => failed.push(index + 1),
        }
    }
    if CANCEL.load(SeqCst) {
        return Err("Cancelled".into());
    }
    let summary = format!("Saved {} of {}", links.len() - failed.len(), links.len());
    if failed.is_empty() {
        Ok(json!({"message":summary}))
    } else {
        Ok(json!({"error":format!("{summary} · Failed lines {failed:?}"),"failed":failed}))
    }
}
fn task(v: Value, base: PathBuf) -> R<Value> {
    let op = v["op"].as_str().unwrap_or("");
    let input = v["link"].as_str().unwrap_or("");
    if op == "batch" {
        return batch(&v, base);
    }
    if op == "slides" {
        return exports::slides(input, &base);
    }
    if op == "transcript" {
        return exports::transcript(&v, &base);
    }
    if op == "channel" {
        let ch = transcripts::channel(input).ok_or("Paste a YouTube channel link or @handle.")?;
        return transcripts::download(&Tools::find(false)?, &ch, &base, v["limit"].as_u64().filter(|n| *n > 0))
            .map(|s| json!({"message":s}));
    }
    let u = url(input).ok_or("Use a YouTube, Shorts or TikTok video link.")?;
    let tools = Tools::find(true)?;
    if op == "inspect" {
        *INFO.lock().unwrap() = None;
        let i = tools.inspect(u)?;
        let poster = temp().join("cover");
        let _ = fs::remove_file(&poster);
        let _ = fs::remove_file(temp().join("preview.mp4"));
        let cover = i.poster.starts_with("https://")
            && execute(
                command(Path::new(CURL))
                    .args([
                        "-q",
                        "-fsSL",
                        "--proto",
                        "=https",
                        "--max-filesize",
                        "8000000",
                        "--max-time",
                        "6",
                        "-o",
                    ])
                    .arg(&poster)
                    .arg(&i.poster),
                |_| {},
            )
            .is_ok();
        if CANCEL.load(SeqCst) {
            return Err("Cancelled".into());
        }
        let result = json!({"info":{"title":i.title,"len":i.len,"res":i.res,"cover":cover}});
        *INFO.lock().unwrap() = Some(i);
        return Ok(result);
    }
    let i = INFO
        .lock()
        .unwrap()
        .clone()
        .filter(|i| i.url == u)
        .ok_or("Please check the link first.")?;
    if op == "frame" {
        let ms = v["ms"].as_u64().filter(|&t| t < i.len).ok_or("Missing frame position.")?;
        let q = *i.res.first().ok_or("No video quality available.")?;
        status(&format!("Reading {q}p video near {}…",clock(ms)));
        let source = if let Some(cached) = i.frame_source.filter(|s| s.fresh()) {
            cached
        } else {
            let source = std::sync::Arc::new(FrameSource::resolve(tools.youtube().arg(&u), q)?);
            if let Some(current) = INFO.lock().unwrap().as_mut().filter(|info| info.url == u) {
                current.frame_source = Some(source.clone());
            }
            source
        };
        let result = exports::frame(&tools.ff, &source, &base, ms, q);
        if result.is_err() {
            if let Some(current) = INFO.lock().unwrap().as_mut().filter(|info| info.url == u) {
                current.frame_source = None;
            }
        }
        let (name,width,height) = result?;
        return Ok(json!({"message": format!("Saved {width} × {height} PNG • {name}")}));
    }
    let preview = op == "preview";
    let (size, start, end) = if preview {
        (
            *i.res
                .iter()
                .find(|&&x| x <= 480)
                .unwrap_or(i.res.last().unwrap()),
            0,
            i.len,
        )
    } else {
        (
            v["size"].as_u64().unwrap_or(0),
            time(v["start"].as_str().unwrap_or("")).ok_or("Check the start time.")?,
            time(v["end"].as_str().unwrap_or("")).ok_or("Check the end time.")?,
        )
    };
    if !i.res.contains(&size) || start >= end || end > i.len {
        return Err(format!(
            "Choose a valid quality and range within {}.",
            clock(i.len)
        ));
    }
    let dir = if preview { temp().join("video") } else { base };
    let result = tools.save(Request {
        url: u,
        title: if preview { "Preview".into() } else { i.title },
        dir: dir.clone(),
        size,
        start,
        end,
        len: i.len,
        silent: !preview && v["format"] == "silent",
        mp3: !preview && v["format"] == "mp3",
    })?;
    if preview {
        fs::rename(
            dir.join(format!("Preview - {size}p.mp4")),
            temp().join("preview.mp4"),
        )
        .map_err(|e| e.to_string())?;
        return Ok(json!({"play":true}));
    }
    remember(&dir, &result);
    Ok(json!({"message":result}))
}
#[cfg(windows)]
fn handle(v: Value) {
    let op = v["op"].as_str().unwrap_or("");
    let base = DIR.with_borrow(Clone::clone);
    match op {
        "init" => notify(
            json!({"dir":base,"updates":update::enabled(),"ready":update::ready(),"version":env!("CARGO_PKG_VERSION"),"busy":BUSY.get()}),
        ),
        "history" | "clearHistory" if !BUSY.get() => {
            if op == "clearHistory" {
                let _ = fs::remove_file(history_file());
            }
            notify(json!({"history":history()}));
        }
        "reveal" => {
            let p = PathBuf::from(v["path"].as_str().unwrap_or(""));
            if !history().contains(&p) || !p.is_absolute() || !p.is_file() {
                notify(json!({"missing":true}));
            } else if Command::new(r"C:\Windows\explorer.exe").arg("/select,").arg(p).spawn().is_err() {
                notify(json!({"revealError":true}));
            }
        }
        "discord" | "github" | "kofi" => unsafe {
            ShellExecuteW(
                null_mut(),
                wide("open").as_ptr(),
                wide(if v["op"]=="kofi" {"https://ko-fi.com/quendu"} else if v["op"]=="github" {"https://github.com/andreigmn/QuenduDock"} else {"https://discord.gg/jqWfQ6aTCs"}).as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            );
        },
        "chooseVideo" if !BUSY.get() => compression::pick(),
        "cancel" => CANCEL.store(true, SeqCst),
        #[cfg(not(any(feature = "store", feature = "private")))]
        "installUpdate" => {
            if !BUSY.get() && !CLOSING.get() && update::request_restart() {
                CLOSING.set(true);
                unsafe {
                    DestroyWindow(WINDOW.load(SeqCst) as _);
                }
            } else {
                notify(
                    json!({"ready":update::ready(),"status":"Update unavailable. Check your settings or try again when idle."}),
                );
            }
        }
        #[cfg(not(any(feature = "store", feature = "private")))]
        "updates" => {
            let failed = update::preference(v["on"] == true).is_err();
            notify(json!({"ready":update::ready(),"updates":update::enabled()}));
            if failed {
                notify(
                    json!({"updates":update::enabled(),"status":"Could not save your preference."}),
                )
            }
        }
        "browse" if !BUSY.get() => unsafe {
            browse(WINDOW.load(SeqCst) as _);
            notify(json!({"dir":DIR.with_borrow(Clone::clone)}))
        },
        "open" => {
            let dir = transcripts::channel(v["channel"].as_str().unwrap_or(""))
                .map(|s| transcripts::folder(&s, &base))
                .filter(|p| p.is_dir())
                .unwrap_or(base);
            if fs::create_dir_all(&dir)
                .and_then(|_| Command::new(r"C:\Windows\explorer.exe").arg(dir).spawn())
                .is_err()
            {
                status("Could not open that folder.")
            }
        }
        "frame" | "compress" | "batch" | "inspect" | "download" | "preview" | "channel" | "transcript"
        | "slides"
            if !BUSY.replace(true) =>
        {
            CANCEL.store(false, SeqCst);
            let source = compression::selected();
            thread::spawn(move || {
                let mut result = if v["op"] == "compress" {
                    source
                        .ok_or_else(|| String::from("Choose a video first."))
                        .and_then(|p| {
                            compression::run(
                                &p,
                                &base,
                                v["mb"].as_u64().unwrap_or(0),
                                v["mode"].as_str().unwrap_or("balanced"),
                            )
                        })
                        .map(|message| json!({"message":message}))
                } else {
                    task(v, base)
                }
                .unwrap_or_else(|e| json!({"error":e}));
                result["done"] = json!(true);
                notify(result);
            });
        }
        _ => {}
    }
}
#[cfg(windows)]
include!("native.rs");
#[cfg(windows)]
unsafe fn run_ui(w: HWND) -> R<()> {
    let path = std::env::temp_dir().join(format!(
        "QuenduDock-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).map_err(|e| e.to_string())?;
    TMP.set(path).unwrap();
    native_loop(w)?;
    let _ = fs::remove_dir_all(temp());
    Ok(())
}
#[cfg(test)]
mod desktop_tests {
    use super::*;
    #[test]
    fn video_links() {
        for s in [
            "https://www.tiktok.com/@creator.name/video/7123456789012345678?lang=en",
            "https://vm.tiktok.com/ZM123456/",
            "vt.tiktok.com/Zxxxxx",
            "tiktok.com/t/Zabc123/",
        ] {
            assert!(url(s).is_some())
        }
        for s in [
            "nottiktok.com/@name/video/7123456789012345678",
            "tiktok.com/@user/photo/7123456789012345678",
            "vm.tiktok.com/../../",
            "www.tiktok.com/@x/video/invalid",
        ] {
            assert!(url(s).is_none())
        }
        assert_eq!(
            transcripts::channel("@QuenduBuilds"),
            Some("https://www.youtube.com/@QuenduBuilds".into())
        );
    }
}
#[test]
#[ignore = "Checks public video metadata using locally installed tools"]
fn live_tiktok_metadata() {
    let tools = Tools::find(true).unwrap();
    let item = tools
        .inspect(url("https://www.tiktok.com/@tiktok/video/7106594312292453675").unwrap())
        .unwrap();
    println!("Duration {} ms, resolutions {:?}", item.len, item.res);
    assert!(item.len > 0 && !item.res.is_empty());
}
#[test]
#[ignore = "Downloads one public TikTok video to a temporary test directory"]
fn live_tiktok_download() {
    let dir = std::env::temp_dir().join(format!("qd-live-video-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    TMP.set(dir.clone()).unwrap();
    let link = "https://www.tiktok.com/@tiktok/video/7106594312292453675";
    let details = task(json!({"op":"inspect","link":link}), dir.clone()).unwrap();
    let i = &details["info"];
    let size = i["res"].as_array().unwrap().last().unwrap();
    let len = i["len"].as_u64().unwrap();
    let result = task(
        json!({"op":"download","link":link,"size":size,"start":"0:00","end":clock(len)}),
        dir.clone(),
    )
    .unwrap();
    let file = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension() == Some("mp4".as_ref()))
        .unwrap();
    let tools = Tools::find(true).unwrap();
    let check = command(&tools.ff.with_file_name(PROBE))
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_name,width,height:format=duration,size",
            "-of",
            "json",
        ])
        .arg(&file)
        .output()
        .unwrap();
    assert!(check.status.success());
    let meta: Value = serde_json::from_slice(&check.stdout).unwrap();
    println!("{result} {meta}");
    assert_eq!(meta["streams"][0]["codec_name"], "h264");
    let seconds = meta["format"]["duration"]
        .as_str()
        .unwrap()
        .parse::<f64>()
        .unwrap();
    assert!((seconds - len as f64 / 1000.).abs() < 1.0);
    execute(
        command(&tools.ff)
            .args(["-v", "error", "-xerror", "-i"])
            .arg(&file)
            .args(["-f", "null", "-"]),
        |_| {},
    )
    .unwrap();
    fs::remove_dir_all(dir).unwrap();
}
