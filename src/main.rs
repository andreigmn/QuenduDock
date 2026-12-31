#![windows_subsystem = "windows"]
mod transcripts;
mod update;
use std::{
    cell::{Cell, RefCell},
    fs,
    io::{BufRead, BufReader, Read},
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst},
    thread,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{Com::*, JobObjects::*, LibraryLoader::*},
    UI::{
        Controls::{DRAWITEMSTRUCT, ODS_DISABLED, ODS_FOCUS, ODS_SELECTED},
        HiDpi::*,
        Input::KeyboardAndMouse::{EnableWindow, SetFocus},
        Shell::*,
        WindowsAndMessaging::*,
    },
};
type R<T> = Result<T, String>;
struct Info {
    url: String,
    title: String,
    len: u64,
    res: Vec<u64>,
}
struct Request {
    url: String,
    title: String,
    dir: PathBuf,
    size: u64,
    start: u64,
    end: u64,
    len: u64,
}
enum Event {
    Status(String),
    Ready(Info),
    Done(String),
}
static CANCEL: AtomicBool = AtomicBool::new(false);
static WINDOW: AtomicIsize = AtomicIsize::new(0);
fn notify(e: Event) {
    unsafe {
        let p = Box::into_raw(Box::new(e));
        if PostMessageW(WINDOW.load(SeqCst) as HWND, WM_APP + 1, 0, p as isize) == 0 {
            drop(Box::from_raw(p))
        }
    }
}
fn status(s: &str) {
    notify(Event::Status(s.into()))
}
fn url(text: &str) -> Option<String> {
    let s = text.trim();
    let s = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
        .unwrap_or(s);
    let (host, path) = s.split_once('/')?;
    let id = match host.to_lowercase().as_str() {
        "youtu.be" => path.split(['?', '#', '/']).next()?,
        "www.youtube.com" | "youtube.com" | "m.youtube.com" | "music.youtube.com" => {
            if let Some(q) = path.strip_prefix("watch?") {
                q.split(['&', '#']).find_map(|s| s.strip_prefix("v="))?
            } else {
                let (kind, id) = path.split_once('/')?;
                if !matches!(kind, "shorts" | "embed" | "live" | "v") {
                    return None;
                }
                id.split(['?', '#', '/']).next()?
            }
        }
        _ => return None,
    };
    (id.len() == 11
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-'))
    .then(|| format!("https://www.youtube.com/watch?v={id}"))
}
fn time(s: &str) -> Option<u64> {
    let parts: Vec<_> = s.trim().split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    let mut ms = 0;
    for (i, x) in parts.iter().enumerate() {
        let v = x.parse::<f64>().ok()?;
        if !v.is_finite()
            || v < 0.
            || v > 9999999.
            || (i > 0 && v >= 60.)
            || (i + 1 < parts.len() && v.fract() != 0.)
        {
            return None;
        }
        ms = ms * 60 + (v * 1000.).round() as u64;
    }
    Some(ms)
}
fn clock(t: u64) -> String {
    let mut s = format!("{}:{:02}", t / 60000, t / 1000 % 60);
    if t % 1000 != 0 {
        s += &format!(".{:03}", t % 1000)
    }
    s
}
fn command(path: &Path) -> Command {
    let mut c = Command::new(path);
    c.creation_flags(0x08000000).stdin(Stdio::null());
    c
}
fn execute(c: &mut Command, mut line: impl FnMut(&str)) -> R<()> {
    if CANCEL.load(SeqCst) {
        return Err("Cancelled".into());
    }
    let mut child = c
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot start {} ({e})", c.get_program().to_string_lossy()))?;
    let job = unsafe {
        let j = CreateJobObjectW(null(), null());
        if !j.is_null() && AssignProcessToJobObject(j, child.as_raw_handle()) == 0 {
            CloseHandle(j);
            null_mut()
        } else {
            j
        }
    };
    let mut errors = child.stderr.take().unwrap();
    let err = thread::spawn(move || {
        let mut s = String::new();
        let _ = errors.read_to_string(&mut s);
        s
    });
    let stdout = child.stdout.take().unwrap();
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        let mut r = BufReader::new(stdout);
        let mut data = String::new();
        while let Ok(n) = r.read_until(b'\n', &mut bytes) {
            if n == 0 {
                break;
            }
            let l = String::from_utf8_lossy(&bytes);
            if l.starts_with("[download]")
                || l.starts_with("[Merger]")
                || l.starts_with("out_time_us=")
            {
                status(l.trim())
            } else {
                data.push_str(&l)
            }
            bytes.clear()
        }
        data
    });
    let result = loop {
        if CANCEL.load(SeqCst) {
            unsafe {
                if !job.is_null() {
                    TerminateJobObject(job, 1);
                }
            }
            let _ = child.kill();
            break child.wait();
        }
        match child.try_wait() {
            Ok(None) => thread::sleep(std::time::Duration::from_millis(100)),
            Ok(Some(v)) => break Ok(v),
            Err(e) => break Err(e),
        }
    };
    unsafe {
        if !job.is_null() {
            CloseHandle(job);
        }
    }
    let error = err.join().unwrap_or_default();
    let output = reader.join().unwrap_or_default();
    if CANCEL.load(SeqCst) {
        return Err("Cancelled".into());
    }
    if !result.map_err(|e| e.to_string())?.success() {
        return Err(error
            .lines()
            .rev()
            .find(|x| x.starts_with("ERROR"))
            .or_else(|| error.lines().last())
            .unwrap_or("Processing failed. Check free disk space.")
            .chars()
            .take(240)
            .collect());
    }
    for l in output.lines() {
        line(l)
    }
    Ok(())
}
struct Tools {
    yt: PathBuf,
    ff: PathBuf,
    node: PathBuf,
}
impl Tools {
    fn find(video: bool) -> R<Self> {
        let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default());
        let root = local.join(r"QuenduDock\tools-v1");
        let yt = root.join("yt-dlp.exe");
        let node = PathBuf::from(r"C:\Program Files\nodejs\node.exe");
        let ff =
            fs::read_dir(local.join(
                r"Microsoft\WinGet\Packages\Gyan.FFmpeg_Microsoft.Winget.Source_8wekyb3d8bbwe",
            ))
            .into_iter()
            .flatten()
            .flatten()
            .map(|d| d.path().join(r"bin\ffmpeg.exe"))
            .find(|p| p.is_file() && p.with_file_name("ffprobe.exe").is_file())
            .unwrap_or_else(|| root.join("ffmpeg.exe"));
        let node = if node.is_file() {
            node
        } else {
            root.join("node.exe")
        };
        if !yt.is_file()
            || !node.is_file()
            || (video && (!ff.is_file() || !ff.with_file_name("ffprobe.exe").is_file()))
        {
            let dir = root.join(format!("setup-{}", std::process::id()));
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let fetch = |name: &str, url: &str, hash: &str, files: &[&str]| -> R<()> {
                use sha2::{Digest, Sha256};
                status(&format!("First setup   •   Downloading {name}…"));
                let path = dir.join("package.tmp");
                execute(
                    command(Path::new(r"C:\Windows\System32\curl.exe"))
                        .args([
                            "-fsSL",
                            "--proto",
                            "=https",
                            "--retry",
                            "2",
                            "--connect-timeout",
                            "20",
                            "-o",
                        ])
                        .arg(&path)
                        .arg(url),
                    |_| {},
                )?;
                let mut sha = Sha256::new();
                let mut file = fs::File::open(&path).map_err(|e| e.to_string())?;
                std::io::copy(&mut file, &mut sha).map_err(|e| e.to_string())?;
                drop(file);
                if format!("{:x}", sha.finalize()) != hash {
                    return Err(format!("{name} verification failed. Please retry."));
                }
                if files.is_empty() {
                    fs::rename(&path, root.join("yt-dlp.exe")).map_err(|e| e.to_string())?;
                } else {
                    status(&format!("First setup   •   Extracting {name}…"));
                    execute(
                        command(Path::new(r"C:\Windows\System32\tar.exe"))
                            .current_dir(&dir)
                            .args(["-xf", "package.tmp"])
                            .args(files),
                        |_| {},
                    )?;
                    for f in files {
                        let p = dir.join(f);
                        let dest = if f.ends_with("/LICENSE") {
                            root.join(format!("{name}-LICENSE.txt"))
                        } else {
                            root.join(p.file_name().unwrap())
                        };
                        if !dest.exists() {
                            fs::rename(p, dest).map_err(|e| e.to_string())?;
                        }
                    }
                }
                Ok(())
            };
            let result = (|| -> R<()> {
                if !yt.is_file() {
                    fetch(
                        "yt-dlp",
                        "https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp.exe",
                        "4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6",
                        &[],
                    )?
                }
                if !node.is_file() {
                    fetch(
                        "Node.js",
                        "https://nodejs.org/dist/v26.14.0/node-v26.14.0-win-x64.zip",
                        "3a86e25cddbf8d669289f91130c59ba6b0d4a0f4726a5a1d85f26ea50806920c",
                        &[
                            "node-v26.14.0-win-x64/node.exe",
                            "node-v26.14.0-win-x64/LICENSE",
                        ],
                    )?
                }
                if video && (!ff.is_file() || !ff.with_file_name("ffprobe.exe").is_file()) {
                    fetch("FFmpeg","https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.zip","b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd",&["ffmpeg-9.1-essentials_build/bin/ffmpeg.exe","ffmpeg-9.1-essentials_build/bin/ffprobe.exe","ffmpeg-9.1-essentials_build/LICENSE"])?
                }
                Ok(())
            })();
            let _ = fs::remove_dir_all(&dir);
            result?;
            if video {
                status("Checking available qualities…");
            }
        }
        Ok(Self { yt, ff, node })
    }
    fn youtube(&self) -> Command {
        let mut c = command(&self.yt);
        c.args([
            "--ignore-config",
            "--no-plugin-dirs",
            "--no-playlist",
            "--no-js-runtimes",
            "--js-runtimes",
            &format!("node:{}", self.node.display()),
            "--ffmpeg-location",
        ])
        .arg(&self.ff)
        .args([
            "--encoding",
            "utf-8",
            "--no-colors",
            "--socket-timeout",
            "20",
            "--retries",
            "3",
        ]);
        c
    }
    fn inspect(&self, url: String) -> R<Info> {
        let mut data = String::new();
        let mut formats = String::new();
        execute(
            self.youtube().args([
                "--print",
                "%(.{title,duration,live_status})j",
                "--print",
                "%(formats.:.{width,height,vcodec})j",
                "--skip-download",
                &url,
            ]),
            |l| {
                if data.is_empty() {
                    data.push_str(l)
                } else {
                    formats.push_str(l)
                }
            },
        )?;
        let streams: serde_json::Value = serde_json::from_str(&formats)
            .map_err(|_| "Could not read the available qualities.")?;
        let d: serde_json::Value =
            serde_json::from_str(&data).map_err(|_| "Could not read video details.")?;
        let len = (d["duration"].as_f64().unwrap_or_default() * 1000.).round() as u64;
        if len == 0 || d["live_status"] == "is_live" {
            return Err("Select a finished video with a known duration.".into());
        }
        let mut res = vec![];
        for f in streams.as_array().ok_or("No video streams.")? {
            if f["vcodec"] == "none" {
                continue;
            }
            if let (Some(w), Some(h)) = (f["width"].as_u64(), f["height"].as_u64()) {
                if w.min(h) > 0 {
                    res.push(w.min(h))
                }
            }
        }
        res.sort_unstable_by(|a, b| b.cmp(a));
        res.dedup();
        if res.is_empty() {
            return Err("No available video quality.".into());
        }
        Ok(Info {
            url,
            title: d["title"]
                .as_str()
                .unwrap_or("Video")
                .replace(['\r', '\n'], " "),
            len,
            res,
        })
    }
    fn save(&self, r: Request) -> R<String> {
        fs::create_dir_all(&r.dir).map_err(|e| e.to_string())?;
        let tmp = r.dir.join(format!(
            ".quendudock-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
        ));
        fs::create_dir(&tmp).map_err(|e| e.to_string())?;
        let result = self.convert(&r, &tmp);
        if fs::remove_dir_all(&tmp).is_err() {
            return Ok(format!(
                "{} • Temporary folder remains at {}",
                result.unwrap_or_else(|e| e),
                tmp.display()
            ));
        }
        result
    }
    fn convert(&self, r: &Request, tmp: &Path) -> R<String> {
        let q = r.size;
        let fmt = [
            format!("[height={q}][width>={q}]"),
            format!("[width={q}][height>={q}]"),
        ]
        .map(|f| format!("bv{f}+ba/b{f}/bv{f}"))
        .join("/");
        execute(
            self.youtube().current_dir(tmp).args([
                "--newline",
                "--progress",
                "--progress-delta",
                "0.4",
                "--no-mtime",
                "--abort-on-unavailable-fragments",
                "-S",
                "vcodec:h264,acodec:aac",
                "-f",
                &fmt,
                "--merge-output-format",
                "mkv",
                "-o",
                "source.%(ext)s",
                &r.url,
            ]),
            |_| {},
        )?;
        let input = fs::read_dir(tmp)
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|d| d.path())
            .find(|p| p.file_stem() == Some("source".as_ref()))
            .ok_or("No video file received.")?;
        let trim = r.start > 0 || r.end != r.len;
        status(if trim {
            "Trimming clip…"
        } else {
            "Preparing MP4…"
        });
        let mut codecs = String::new();
        execute(
            command(&self.ff.with_file_name("ffprobe.exe"))
                .args([
                    "-v",
                    "error",
                    "-show_entries",
                    "stream=codec_name",
                    "-of",
                    "csv=p=0",
                ])
                .arg(&input),
            |s| {
                codecs += s;
                codecs.push('\n')
            },
        )?;
        let mut c = command(&self.ff);
        c.current_dir(tmp)
            .args(["-nostdin", "-v", "error", "-progress", "pipe:1"]);
        if trim {
            c.args(["-ss", &(r.start as f64 / 1000.).to_string()]);
        }
        c.arg("-i").arg(&input);
        if trim {
            c.args(["-t", &((r.end - r.start) as f64 / 1000.).to_string()]);
        }
        c.args(["-map", "0:v:0", "-map", "0:a:0?", "-c:v"]);
        if !trim && codecs.lines().any(|s| s == "h264") {
            c.arg("copy");
        } else {
            c.args([
                "libx264",
                "-preset",
                "veryfast",
                "-crf",
                "18",
                "-threads",
                "3",
                "-pix_fmt",
                "yuv420p",
                "-vf",
                "pad=ceil(iw/2)*2:ceil(ih/2)*2",
            ]);
        }
        if !trim && codecs.lines().any(|s| s == "aac") {
            c.args(["-c:a", "copy"]);
        } else {
            c.args(["-c:a", "aac", "-b:a", "192k"]);
        }
        execute(c.args(["-movflags", "+faststart", "result.mp4"]), |_| {})?;
        let mut name: String = r
            .title
            .chars()
            .take(85)
            .map(|c| {
                if c.is_control() || "<>:\"/\\|?*".contains(c) {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        name = name.trim_matches([' ', '.']).to_string();
        if name.is_empty() || name.split('.').next().unwrap_or("").len() <= 4 {
            name = format!("Video - {name}")
        }
        name += &format!(" - {q}p");
        if trim {
            name += &format!(" ({}-{}s)", r.start as f64 / 1000., r.end as f64 / 1000.)
        }
        for i in 1..10000 {
            let suffix = if i == 1 {
                String::new()
            } else {
                format!(" ({i})")
            };
            let file = format!("{name}{suffix}.mp4");
            let dest = r.dir.join(&file);
            if dest.exists() {
                continue;
            }
            if unsafe {
                MoveFileWLocal(
                    wide(&tmp.join("result.mp4").to_string_lossy()).as_ptr(),
                    wide(&dest.to_string_lossy()).as_ptr(),
                )
            } != 0
            {
                return Ok(format!("Saved  •  {file}"));
            }
            if !dest.exists() {
                return Err(std::io::Error::last_os_error().to_string());
            }
        }
        Err("Choose another folder.".into())
    }
}
#[link(name = "kernel32")]
extern "system" {
    #[link_name = "MoveFileW"]
    fn MoveFileWLocal(src: *const u16, dst: *const u16) -> i32;
}
thread_local! {
 static INFO:RefCell<Option<Info>>=const{RefCell::new(None)};
 static DIR:RefCell<PathBuf>=RefCell::new(PathBuf::new());
 static BUSY:Cell<bool>=const{Cell::new(false)};
 static CLOSING:Cell<bool>=const{Cell::new(false)};
 static LENGTH:Cell<u64>=const{Cell::new(1)};
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe fn item(id: i32) -> HWND {
    GetDlgItem(WINDOW.load(SeqCst) as HWND, id)
}
unsafe fn set(id: i32, s: &str) {
    SetWindowTextW(item(id), wide(s).as_ptr());
}
unsafe fn text(id: i32) -> String {
    let mut b = vec![0; GetWindowTextLengthW(item(id)) as usize + 1];
    let n = GetWindowTextW(item(id), b.as_mut_ptr(), b.len() as i32);
    String::from_utf16_lossy(&b[..n as usize])
}
unsafe fn busy(on: bool) {
    BUSY.set(on);
    let ready = INFO.with_borrow(|v| v.is_some());
    if !ready {
        SendMessageW(item(4), CB_RESETCONTENT, 0, 0);
        SendMessageW(
            item(4),
            CB_ADDSTRING,
            0,
            wide("Best available").as_ptr() as isize,
        );
        SendMessageW(item(4), CB_SETCURSEL, 0, 0);
    }
    for id in [1, 2, 4, 5, 6, 8] {
        EnableWindow(item(id), (!on && (id <= 2 || id == 8 || ready)) as i32);
    }
    set(
        10,
        if on {
            "Cancel"
        } else if transcripts::channel(&text(1)).is_some() {
            "Download transcripts"
        } else if ready || text(1).trim().is_empty() {
            "Download MP4"
        } else {
            "Check link"
        },
    );
    EnableWindow(item(10), (on || !text(1).trim().is_empty()) as i32);
}
unsafe fn launch(download: bool) {
    if BUSY.get() {
        return;
    }
    if let Some(channel) = transcripts::channel(&text(1)) {
        let dir = DIR.with_borrow(Clone::clone);
        CANCEL.store(false, SeqCst);
        busy(true);
        set(9, "Listing channel videos…");
        thread::spawn(move || {
            let result =
                Tools::find(false).and_then(|tools| transcripts::download(&tools, &channel, &dir));
            notify(Event::Done(result.unwrap_or_else(|e| e)));
        });
        return;
    }
    let Some(link) = url(&text(1)) else {
        set(9, "Paste a YouTube video, Shorts or channel link.");
        return;
    };
    let mut task = None;
    if download {
        task = INFO.with_borrow(|v| {
            let info = v.as_ref()?;
            let start = time(&text(5))?;
            let end = time(&text(6))?;
            if start >= end || end > info.len {
                return None;
            }
            let size = *info
                .res
                .get(SendMessageW(item(4), CB_GETCURSEL, 0, 0) as usize)?;
            LENGTH.set(end - start);
            Some(Request {
                url: info.url.clone(),
                title: info.title.clone(),
                dir: DIR.with_borrow(Clone::clone),
                size,
                start,
                end,
                len: info.len,
            })
        });
        if task.is_none() {
            set(
                9,
                "Check the trim times. Start must be before end and within the video.",
            );
            return;
        }
    }
    CANCEL.store(false, SeqCst);
    busy(true);
    set(
        9,
        if download {
            "Connecting to YouTube…"
        } else {
            "Checking available qualities…"
        },
    );
    thread::spawn(move || {
        let e = Tools::find(true).and_then(|tools| match task {
            Some(r) => tools.save(r).map(Event::Done),
            None => tools.inspect(link).map(Event::Ready),
        });
        notify(e.unwrap_or_else(Event::Done));
    });
}
unsafe fn folder(p: PathBuf) {
    DIR.replace(p);
    set(7, &output_folder().to_string_lossy());
}
unsafe fn output_folder() -> PathBuf {
    DIR.with_borrow(|p| match transcripts::channel(&text(1)) {
        Some(url) => transcripts::folder(&url, p),
        None => p.clone(),
    })
}
unsafe fn browse(w: HWND) {
    let mut b: BROWSEINFOW = std::mem::zeroed();
    let title = wide("Choose a parent folder for downloads");
    b.hwndOwner = w;
    b.lpszTitle = title.as_ptr();
    b.ulFlags = 0x51;
    let pid = SHBrowseForFolderW(&b);
    if !pid.is_null() {
        let mut path = [0u16; 260];
        if SHGetPathFromIDListW(pid, path.as_mut_ptr()) != 0 {
            folder(PathBuf::from(String::from_utf16_lossy(
                path.split(|&x| x == 0).next().unwrap(),
            )))
        }
        CoTaskMemFree(pid as _);
    }
}
unsafe extern "system" fn procwin(w: HWND, m: u32, a: usize, b: isize) -> isize {
    match m {
        WM_COMMAND => {
            let id = (a & 65535) as i32;
            let code = (a >> 16) as u32;
            if id == 21 && code == 0 {
                let on = SendMessageW(item(21), BM_GETCHECK, 0, 0) != 0;
                if update::preference(on).is_err() {
                    SendMessageW(item(21), BM_SETCHECK, (!on) as usize, 0);
                    set(9, "Could not save your update preference.");
                } else {
                    set(
                        9,
                        if on {
                            "Automatic updates enabled."
                        } else {
                            "Automatic updates disabled."
                        },
                    );
                    set(20, concat!("v", env!("CARGO_PKG_VERSION")));
                }
                return 0;
            }
            if id == 1 && code == EN_CHANGE && !BUSY.get() {
                KillTimer(w, 1);
                INFO.replace(None);
                SendMessageW(item(4), CB_RESETCONTENT, 0, 0);
                set(5, "0:00");
                set(6, "");
                let channel = transcripts::channel(&text(1)).is_some();
                set(7, &output_folder().to_string_lossy());
                for id in [4, 5, 6, 15, 16, 17, 22, 23, 24, 25, 26, 27] {
                    ShowWindow(
                        item(id),
                        if (id >= 22) == channel {
                            SW_SHOW
                        } else {
                            SW_HIDE
                        },
                    );
                }
                InvalidateRect(w, null(), 1);
                if channel {
                    set(
                        3,
                        "Channel transcripts   •   Videos, Shorts and archived streams",
                    );
                    set(
                        9,
                        "Open folder shows the channel files. Run again to skip saved videos.",
                    );
                    busy(false);
                    return 0;
                }
                set(3, "");
                set(9, "Use m:ss or h:mm:ss to trim, or keep the full video.");
                busy(false);
                if !text(1).trim().is_empty() {
                    SetTimer(w, 1, 450, None);
                }
            }
            if code == 0 {
                match id {
                    2 => {
                        SendMessageW(item(1), EM_SETSEL_LOCAL, 0, -1);
                        SendMessageW(item(1), WM_PASTE, 0, 0);
                        SetFocus(item(1));
                    }
                    8 => browse(w),
                    10 => {
                        KillTimer(w, 1);
                        if BUSY.get() {
                            CANCEL.store(true, SeqCst);
                            set(9, "Cancelling…");
                            EnableWindow(item(10), 0);
                        } else {
                            let ready = INFO.with_borrow(|v| v.is_some());
                            launch(ready)
                        }
                    }
                    11 => {
                        let p = output_folder();
                        if fs::create_dir_all(&p).is_ok() {
                            let _ = Command::new(r"C:\Windows\explorer.exe").arg(p).spawn();
                        } else {
                            set(9, "Cannot open that folder.")
                        }
                    }
                    _ => {}
                }
            }
            return 0;
        }
        WM_TIMER => {
            if a == 1 {
                KillTimer(w, 1);
                if transcripts::channel(&text(1)).is_none() {
                    launch(false);
                }
                return 0;
            }
        }
        x if x == WM_APP + 1 => {
            let event = *Box::from_raw(b as *mut Event);
            match event {
                Event::Status(s) => {
                    if !CANCEL.load(SeqCst) {
                        if let Some(num) = s.strip_prefix("out_time_us=") {
                            if let Ok(us) = num.parse::<u64>() {
                                set(
                                    9,
                                    &format!(
                                        "Preparing MP4   {}%",
                                        (us / 10 / LENGTH.get()).min(100)
                                    ),
                                )
                            }
                        } else {
                            set(
                                9,
                                &s.replace("[download]", "Downloading")
                                    .replace("[Merger]", "Combining audio and video"),
                            )
                        }
                    }
                    return 0;
                }
                Event::Ready(i) => {
                    SendMessageW(item(4), CB_RESETCONTENT, 0, 0);
                    set(3, &format!("{}   •   {}", clock(i.len), i.title));
                    for q in &i.res {
                        SendMessageW(
                            item(4),
                            CB_ADDSTRING,
                            0,
                            wide(&format!("{q}p")).as_ptr() as isize,
                        );
                    }
                    SendMessageW(item(4), CB_SETCURSEL, 0, 0);
                    set(6, &clock(i.len));
                    INFO.replace(Some(i));
                    set(
                        9,
                        "Ready to download   •   Edit the times to trim your clip.",
                    )
                }
                Event::Done(s) => set(9, &s),
            }
            busy(false);
            if CLOSING.get() {
                DestroyWindow(w);
            }
            return 0;
        }
        x if x == WM_APP + 2 => {
            if update::enabled() {
                set(20, "Update on close");
            }
            return 0;
        }
        WM_CLOSE => {
            if BUSY.get() {
                CLOSING.set(true);
                CANCEL.store(true, SeqCst);
                set(9, "Cancelling…");
                return 0;
            }
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return 0;
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(w, &mut ps);
            let sc = |v: i32| (v * GetDpiForSystem() as i32 + 48) / 96;
            let icon = SendMessageW(w, WM_GETICON, ICON_BIG as usize, 0) as HICON;
            DrawIconEx(
                dc,
                sc(28),
                sc(22),
                icon,
                sc(48),
                sc(48),
                0,
                null_mut(),
                DI_NORMAL,
            );
            let frame = |x, y, r, d, col, fill| {
                let pen = CreatePen(PS_SOLID, 1, col);
                let bg = CreateSolidBrush(fill);
                let old = SelectObject(dc, pen as _);
                let prev = SelectObject(dc, bg as _);
                RoundRect(dc, sc(x), sc(y), sc(r), sc(d), sc(14), sc(14));
                SelectObject(dc, old);
                SelectObject(dc, prev);
                DeleteObject(pen as _);
                DeleteObject(bg as _);
            };
            frame(28, 125, 460, 165, 0xe3d8cd, 0xffffff);
            if transcripts::channel(&text(1)).is_some() {
                frame(28, 239, 204, 279, 0xe3d8cd, 0xffffff);
            }
            frame(222, 239, 390, 279, 0xe3d8cd, 0xffffff);
            frame(408, 239, 576, 279, 0xe3d8cd, 0xffffff);
            frame(28, 330, 460, 370, 0xfaf6f3, 0xfaf6f3);
            frame(28, 88, 576, 89, 0xf1ebe6, 0xf1ebe6);
            EndPaint(w, &ps);
            return 0;
        }
        WM_DRAWITEM => {
            let d = &*(b as *const DRAWITEMSTRUCT);
            let dc = d.hDC;
            let id = d.CtlID as i32;
            let disabled = d.itemState & ODS_DISABLED != 0;
            let pressed = d.itemState & ODS_SELECTED != 0;
            let bg = if id == 10 {
                if disabled {
                    0xf6a57d
                } else if pressed {
                    0xbb4516
                } else {
                    0xed6221
                }
            } else if pressed {
                0xf7decd
            } else {
                0xfff2ea
            };
            let brush = CreateSolidBrush(bg);
            let old = SelectObject(dc, brush as _);
            let pen = SelectObject(dc, GetStockObject(NULL_PEN));
            let mut r = d.rcItem;
            FillRect(dc, &r, GetStockObject(WHITE_BRUSH) as HBRUSH);
            let rad = GetDpiForSystem() as i32 / 6;
            RoundRect(dc, 0, 0, r.right, r.bottom, rad, rad);
            SelectObject(dc, old);
            SelectObject(dc, pen);
            DeleteObject(brush as _);
            let prev = SelectObject(dc, SendMessageW(d.hwndItem, WM_GETFONT, 0, 0) as _);
            SetTextColor(
                dc,
                if id == 10 {
                    0xffffff
                } else if disabled {
                    0xb59e8b
                } else {
                    0xc34c1b
                },
            );
            SetBkMode(dc, TRANSPARENT as _);
            DrawTextW(
                dc,
                wide(&text(id)).as_ptr(),
                -1,
                &mut r,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            if d.itemState & ODS_FOCUS != 0 {
                InflateRect(&mut r, -4, -4);
                DrawFocusRect(dc, &r);
            }
            SelectObject(dc, prev);
            return 1;
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT => {
            SetBkMode(a as _, TRANSPARENT as i32);
            let id = GetDlgCtrlID(b as _);
            SetTextColor(
                a as _,
                match id {
                    9 => 0xb85221,
                    13 | 18 | 7 => 0x806c59,
                    _ => 0x392517,
                },
            );
            if id == 7 {
                SetDCBrushColor(a as _, 0xfaf6f3);
                return GetStockObject(DC_BRUSH) as isize;
            }
            return GetStockObject(WHITE_BRUSH) as isize;
        }
        _ => {}
    }
    DefWindowProcW(w, m, a, b)
}
const EM_SETSEL_LOCAL: u32 = 0xb1;
fn main() {
    unsafe {
        SetProcessDPIAware();
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let ins = GetModuleHandleW(null());
        let name = wide("QuenduDockNative");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.hInstance = ins;
        wc.hIcon = LoadIconW(ins, 1 as _);
        wc.lpszClassName = name.as_ptr();
        wc.lpfnWndProc = Some(procwin);
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        wc.hbrBackground = GetStockObject(WHITE_BRUSH) as _;
        RegisterClassW(&wc);
        let dpi = GetDpiForSystem() as i32;
        let scale = |v: i32| (v * dpi + 48) / 96;
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: scale(604),
            bottom: scale(501),
        };
        AdjustWindowRect(&mut rect, style, 0);
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        let w = CreateWindowExW(
            0,
            name.as_ptr(),
            wide("QuenduDock").as_ptr(),
            style,
            (GetSystemMetrics(SM_CXSCREEN) - width) / 2,
            (GetSystemMetrics(SM_CYSCREEN) - height) / 2,
            width,
            height,
            null_mut(),
            null_mut(),
            ins,
            null(),
        );
        if w.is_null() {
            return;
        }
        WINDOW.store(w as isize, SeqCst);
        let ico = LoadImageW(ins, 1 as _, IMAGE_ICON, scale(48), scale(48), 0);
        SendMessageW(w, WM_SETICON, ICON_BIG as usize, ico as isize);
        let font = |size: i32, weight: i32| {
            CreateFontW(
                -scale(size),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                wide("Segoe UI").as_ptr(),
            )
        };
        let regular = font(15, 400);
        let bold = font(15, 600);
        let big = font(26, 700);
        let add = |id: i32, kind: &str, label: &str, x, y, dx, dy, flags: u32, f: HFONT| {
            let extra = 0;
            let flags = if kind == "BUTTON" && id != 21 {
                BS_OWNERDRAW as u32
            } else {
                flags
            };
            let tab = if kind == "STATIC" { 0 } else { WS_TABSTOP };
            let h = CreateWindowExW(
                extra,
                wide(kind).as_ptr(),
                wide(label).as_ptr(),
                WS_CHILD | WS_VISIBLE | tab | flags,
                scale(x),
                scale(y),
                scale(dx),
                scale(dy),
                w,
                id as _,
                ins,
                null(),
            );
            SendMessageW(h, WM_SETFONT, f as usize, 1);
            if kind == "EDIT" {
                SendMessageW(h, 0xd3, 3, 6 | (6 << 16));
            }
        };
        let label = |id, s, x, y, dx, f| add(id, "STATIC", s, x, y, dx, 24, 0x4080, f);
        add(12, "STATIC", "QuenduDock", 89, 18, 300, 35, 0, big);
        label(13, "YouTube videos and transcripts", 90, 52, 330, regular);
        label(14, "Video or channel link", 28, 100, 200, bold);
        add(
            1,
            "EDIT",
            "",
            34,
            135,
            420,
            23,
            ES_AUTOHSCROLL as _,
            regular,
        );
        SendMessageW(
            item(1),
            0x1501,
            1,
            wide("Paste a video for MP4 or a channel for transcripts").as_ptr() as isize,
        );
        add(2, "BUTTON", "Paste", 472, 125, 104, 40, 0, bold);
        label(3, "", 28, 174, 548, regular);
        label(15, "Quality", 28, 213, 164, bold);
        label(16, "Start", 222, 213, 154, bold);
        label(17, "End", 408, 213, 154, bold);
        add(
            4,
            "COMBOBOX",
            "",
            28,
            239,
            176,
            300,
            CBS_DROPDOWNLIST as u32 | WS_VSCROLL,
            regular,
        );
        SendMessageW(item(4), CB_SETITEMHEIGHT, usize::MAX, scale(34) as isize);
        add(
            5,
            "EDIT",
            "0:00",
            228,
            249,
            156,
            23,
            ES_AUTOHSCROLL as _,
            regular,
        );
        add(
            6,
            "EDIT",
            "",
            414,
            249,
            156,
            23,
            ES_AUTOHSCROLL as _,
            regular,
        );

        for (id, x, heading, value) in [
            (22, 28, "Format", "Plain text (.txt)"),
            (23, 222, "Captions", "Manual or auto"),
            (24, 408, "Language", "English if available"),
        ] {
            label(id, heading, x, 213, 164, bold);
            label(id + 3, value, x + 10, 249, 150, regular);
            ShowWindow(item(id), SW_HIDE);
            ShowWindow(item(id + 3), SW_HIDE);
        }
        label(19, "Save to", 28, 306, 200, bold);
        add(7, "STATIC", "", 40, 340, 406, 22, 0x8080, regular);
        add(8, "BUTTON", "Change", 472, 330, 104, 40, 0, bold);
        add(
            9,
            "STATIC",
            "Use m:ss or h:mm:ss to trim, or keep the full video.",
            28,
            386,
            548,
            46,
            0x80,
            regular,
        );
        add(10, "BUTTON", "Check link", 28, 427, 360, 46, 0, bold);
        add(11, "BUTTON", "Open folder", 400, 427, 176, 46, 0, bold);
        let mut path = [0u16; 260];
        let base = if SHGetFolderPathW(
            null_mut(),
            CSIDL_MYVIDEO as i32,
            null_mut(),
            0,
            path.as_mut_ptr(),
        ) == 0
        {
            PathBuf::from(String::from_utf16_lossy(
                path.split(|&x| x == 0).next().unwrap(),
            ))
        } else {
            PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Videos")
        };
        SendMessageW(item(6), 0x1501, 1, wide("Full length").as_ptr() as isize);
        folder(base.join("QuenduDock"));
        busy(false);
        add(
            20,
            "STATIC",
            concat!("v", env!("CARGO_PKG_VERSION")),
            398,
            21,
            178,
            24,
            2,
            regular,
        );
        add(
            21,
            "BUTTON",
            "Automatic updates",
            421,
            49,
            155,
            25,
            BS_AUTOCHECKBOX as _,
            regular,
        );
        let on = update::enabled();
        SendMessageW(item(21), BM_SETCHECK, on as usize, 0);
        ShowWindow(w, SW_SHOW);
        update::start(on);
        SetFocus(item(1));
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_CHAR
                && msg.wParam == 1
                && [1, 5, 6].iter().any(|id| item(*id) == msg.hwnd)
            {
                SendMessageW(msg.hwnd, EM_SETSEL_LOCAL, 0, -1);
                continue;
            }
            if IsDialogMessageW(w, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        CoUninitialize();
        update::finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalizes_links() {
        for s in [
            "https://youtu.be/abcdefghijk?t=30",
            "youtube.com/shorts/abcdefghijk",
            "https://www.youtube.com/watch?v=abcdefghijk&list=example",
        ] {
            assert_eq!(
                url(s).as_deref(),
                Some("https://www.youtube.com/watch?v=abcdefghijk")
            );
        }
    }
    #[test]
    fn rejects_other_hosts_and_malformed_ids() {
        for s in [
            "https://youtube.com.example.org/watch?v=abcdefghijk",
            "https://youtu.be/abc",
            "youtube.com/watch?v=abcdefghij!",
        ] {
            assert!(url(s).is_none());
        }
    }
    #[test]
    fn validates_times() {
        assert_eq!(time("1:02:03.5"), Some(3723500));
        assert_eq!(time("1:60"), None);
        assert_eq!(time("-1"), None);
        assert_eq!(time(&clock(123456)), Some(123456));
    }
}
