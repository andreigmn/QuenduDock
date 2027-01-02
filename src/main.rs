#![cfg_attr(windows,windows_subsystem = "windows")]
#[cfg(unix)]
include!("unix.rs");
#[cfg(windows)]
mod consent;
mod compression;
mod exports;
mod transcripts;
#[cfg(not(any(feature = "store", feature = "private")))]
#[cfg(windows)]
mod update;
#[cfg(any(feature = "store", feature = "private"))]
mod update {
    pub fn enabled() -> bool { false }
    pub fn ready() -> bool { false }
}

#[cfg(feature = "store")]
const DATA_DIR: &str = "QuenduDock.Store";
#[cfg(not(feature = "store"))]
const DATA_DIR: &str = "QuenduDock";
#[cfg(windows)]
use std::os::windows::{io::AsRawHandle, process::CommandExt};
use std::{
    cell::{Cell, RefCell},
    fs,
    io::{BufRead, BufReader, Read},

    path::{Path, PathBuf},
    process::{Command, Stdio},
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst},
    thread,
};
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{Com::*, JobObjects::*, LibraryLoader::*},
    UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
};
const PROBE:&str=if cfg!(windows){"ffprobe.exe"}else{"ffprobe"};
const CURL:&str=if cfg!(windows){r"C:\Windows\System32\curl.exe"}else{"curl"};
type R<T> = Result<T, String>;
#[derive(Clone)]
struct Info {
    url: String,
    title: String,
    len: u64,
    res: Vec<u64>,
    poster: String,
    frame_source: Option<std::sync::Arc<FrameSource>>,
}
mod frame_source;
#[cfg(unix)]
mod ranges;
use frame_source::FrameSource;
struct Request {
    silent: bool,
    mp3: bool,
    url: String,
    title: String,
    dir: PathBuf,
    size: u64,
    start: u64,
    end: u64,
    len: u64,
}
type Event = serde_json::Value;
static CANCEL: AtomicBool = AtomicBool::new(false);
#[cfg(windows)]
static WINDOW: AtomicIsize = AtomicIsize::new(0);
// Keep Rust values in-process. Window messages carry only a wake-up signal.
#[cfg(windows)]
static EVENTS: std::sync::Mutex<std::collections::VecDeque<Event>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());
#[cfg(windows)]
fn notify(e: Event) {
    let w = WINDOW.load(SeqCst) as HWND;
    if w.is_null() {
        return;
    }
    let mut queue = EVENTS.lock().unwrap();
    queue.push_back(e);
    if unsafe { PostMessageW(w, WM_APP + 1, 0, 0) } == 0 {
        queue.pop_back();
    }
}
fn status(s: &str) {
    notify(json!({"status":s}))
}
fn url(text: &str) -> Option<String> {
    let s = text.trim();
    let s = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
        .unwrap_or(s);
    let (host, path) = s.split_once('/')?;
    if host.to_ascii_lowercase().ends_with("tiktok.com") {
        return tiktok(&host.to_ascii_lowercase(), path);
    }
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
    #[cfg(windows)]
    c.creation_flags(0x08000000);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c,0);
    c.stdin(Stdio::null());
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
#[cfg(windows)]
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
        // Drain stderr continuously, retaining only its useful tail.
        let mut tail = Vec::new();
        let mut chunk = [0; 8192];
        while let Ok(n) = errors.read(&mut chunk) {
            if n == 0 {
                break;
            }
            if tail.len() + n > 65536 {
                tail.drain(..32768);
            }
            tail.extend_from_slice(&chunk[..n]);
        }
        String::from_utf8_lossy(&tail).into_owned()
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
            #[cfg(unix)]
            unsafe { libc::kill(-(child.id() as i32),libc::SIGKILL); }
            #[cfg(windows)]
            unsafe {
                if !job.is_null() {
                    TerminateJobObject(job, 1);
                }
            }
            let _ = child.kill();
            break child.wait();
        }
        match child.try_wait() {
            #[cfg(unix)]
            Ok(None) => thread::sleep(std::time::Duration::from_millis(75)),
            #[cfg(windows)]
            Ok(None) => unsafe {
                windows_sys::Win32::System::Threading::WaitForSingleObject(
                    child.as_raw_handle(),
                    100,
                );
            },
            Ok(Some(v)) => break Ok(v),
            Err(e) => break Err(e),
        }
    };
    #[cfg(windows)]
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
        Self::locate(video, false)
    }
#[cfg(windows)]
    fn locate(video: bool, local_only: bool) -> R<Self> {
        let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default());
        let root = local.join(DATA_DIR).join("tools-v1");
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
            .find(|p| p.is_file() && p.with_file_name(PROBE).is_file())
            .unwrap_or_else(|| root.join("ffmpeg.exe"));
        let node = if node.is_file() {
            node
        } else {
            root.join("node.exe")
        };
        if (!local_only && (!yt.is_file() || !node.is_file()))
            || (video && (!ff.is_file() || !ff.with_file_name(PROBE).is_file()))
        {
            #[cfg(feature = "store")]
            {
                let mut missing = Vec::new();
                if !local_only && !yt.is_file() { missing.push("yt-dlp from GitHub"); }
                if !local_only && !node.is_file() { missing.push("Node.js from nodejs.org"); }
                if video && (!ff.is_file() || !ff.with_file_name(PROBE).is_file()) {
                    missing.push("FFmpeg and FFprobe from GitHub");
                }
                let prompt = format!("Download and run {}?\n\nQuenduDock needs these tools for this task. It verifies the downloads and keeps the tools on this PC for future use.", missing.join(", "));
                let choice = unsafe {
                    MessageBoxW(WINDOW.load(SeqCst) as HWND, wide(&prompt).as_ptr(),
                        wide("QuenduDock media tools").as_ptr(), MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION)
                };
                if choice != IDYES { return Err("Setup cancelled.".into()); }
                if CANCEL.load(SeqCst) { return Err("Cancelled.".into()); }
            }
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
                if !local_only && !yt.is_file() {
                    fetch(
                        "yt-dlp",
                        "https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp.exe",
                        "4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6",
                        &[],
                    )?
                }
                if !local_only && !node.is_file() {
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
                if video && (!ff.is_file() || !ff.with_file_name(PROBE).is_file()) {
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
#[cfg(windows)]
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
                "%(.{title,duration,live_status,thumbnail})j",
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
            frame_source: None,
            poster: d["thumbnail"].as_str().unwrap_or("").into(),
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
            return Err(format!(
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
        .map(|f| {
            if r.silent {
                format!("bv{f}/b{f}")
            } else {
                format!("bv{f}+ba/b{f}/bv{f}")
            }
        })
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
                if r.mp3 { "ba/b" } else { &fmt },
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
        self.export_mp4(r, tmp, &input)
    }
    fn export_mp4(&self, r: &Request, tmp: &Path, input: &Path) -> R<String> {
        let q = r.size;
        let trim = r.start > 0 || r.end != r.len;
        status(if trim {
            "Trimming clip…"
        } else {
            "Preparing MP4…"
        });
        let mut codecs = String::new();
        execute(
            command(&self.ff.with_file_name(PROBE))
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
        if r.mp3 {
            execute(
                c.args([
                    "-map",
                    "0:a:0",
                    "-vn",
                    "-c:a",
                    "libmp3lame",
                    "-b:a",
                    "192k",
                    "result.mp3",
                ]),
                |_| {},
            )?;
        } else {
            c.args(["-map", "0:v:0"]);
            if r.silent {
                c.arg("-an");
            } else {
                c.args(["-map", "0:a:0?"]);
            }
            c.arg("-c:v");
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
            if !r.silent {
                if !trim && codecs.lines().any(|s| s == "aac") {
                    c.args(["-c:a", "copy"]);
                } else {
                    c.args(["-c:a", "aac", "-b:a", "192k"]);
                }
            }
            execute(c.args(["-movflags", "+faststart", "result.mp4"]), |_| {})?;
        }
        let ext = if r.mp3 { "mp3" } else { "mp4" };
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
        if !r.mp3 {
            name += &format!(" - {q}p");
        }
        if trim {
            name += &format!(" ({}-{}s)", r.start as f64 / 1000., r.end as f64 / 1000.)
        }
        if r.silent {
            name += " - silent";
        }
        for i in 1..10000 {
            let suffix = if i == 1 {
                String::new()
            } else {
                format!(" ({i})")
            };
            let file = format!("{name}{suffix}.{ext}");
            let dest = r.dir.join(&file);
            if dest.exists() {
                continue;
            }
            if commit_file(&tmp.join(format!("result.{ext}")), &dest)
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
#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    #[link_name = "MoveFileW"]
    fn MoveFileWLocal(src: *const u16, dst: *const u16) -> i32;
}
#[cfg(windows)]
fn commit_file(src:&Path,dst:&Path)->bool {
    unsafe { MoveFileWLocal(wide(&src.to_string_lossy()).as_ptr(),wide(&dst.to_string_lossy()).as_ptr()) != 0 }
}
#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
#[cfg(windows)]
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
            DIR.replace(PathBuf::from(String::from_utf16_lossy(
                path.split(|&x| x == 0).next().unwrap(),
            )));
        }
        CoTaskMemFree(pid as _);
    }
}
include!("desktop.rs");
#[cfg(windows)]
fn main() {
    unsafe {
        SetProcessDPIAware();
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let profile = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(DATA_DIR);
        if !consent::accepted(&profile) {
            let title = wide("QuenduDock · Responsible use");
            let message = wide(&format!("{}\n\n{}\n\nDo you agree to these rules? Choose Yes to continue or No to exit.", consent::RULES, consent::NOTICE));
            if MessageBoxW(null_mut(), message.as_ptr(), title.as_ptr(),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION) != IDYES {
                return;
            }
            if consent::agree(&profile).is_err() {
                MessageBoxW(null_mut(), wide(consent::ERROR).as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR);
                return;
            }
        }
        let ins = GetModuleHandleW(null());
        let name = wide("QuenduDockNative");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.hInstance = ins;
        wc.hIcon = LoadIconW(ins, 1 as _);
        wc.lpszClassName = name.as_ptr();
        wc.lpfnWndProc = Some(procwin);
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        wc.hbrBackground = null_mut();
        RegisterClassW(&wc);
        let dpi = GetDpiForSystem() as i32;
        let scale = |v: i32| (v * dpi + 48) / 96;
        let style = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: scale(1156),
            bottom: scale(688),
        };
        AdjustWindowRect(&mut rect, style, 0);
        let width = (rect.right - rect.left).min(GetSystemMetrics(SM_CXSCREEN) - 30);
        let height = (rect.bottom - rect.top).min(GetSystemMetrics(SM_CYSCREEN) - scale(90));
        let w = CreateWindowExW(
            0,
            name.as_ptr(),
            wide(if cfg!(feature = "private") { "QuenduDock · Private" } else { "QuenduDock" }).as_ptr(),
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
        let small = LoadImageW(
            ins,
            1 as _,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_SHARED,
        );
        SendMessageW(w, WM_SETICON, ICON_SMALL as usize, small as isize);
        let ico = LoadImageW(ins, 1 as _, IMAGE_ICON, scale(48), scale(48), 0);
        SendMessageW(w, WM_SETICON, ICON_BIG as usize, ico as isize);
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

        DIR.replace(base.join("QuenduDock"));
        if let Err(e) = run_ui(w) {
            MessageBoxW(w, wide(&e).as_ptr(), name.as_ptr(), MB_ICONERROR);
        }
        CoUninitialize();
        #[cfg(not(any(feature = "store", feature = "private")))]
        update::finish();
    }
}
#[cfg(test)]
mod tests {
    #[cfg(feature = "store")]
    #[test]
    fn store_has_separate_settings_and_no_pending_update() {
        assert_eq!(super::DATA_DIR, "QuenduDock.Store");
        assert!(!super::update::enabled());
        assert!(!super::update::ready());
        assert!(super::history_file().ends_with(r"QuenduDock.Store\history.json"));
    }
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

#[test]
#[ignore = "Set QD_FFMPEG to the path of ffmpeg.exe with ffprobe alongside it"]
fn export_audio_tracks() {
    let dir = std::env::temp_dir().join(format!("qd-export-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let tools = Tools {
        ff: std::env::var_os("QD_FFMPEG").unwrap().into(),
        yt: PathBuf::new(),
        node: PathBuf::new(),
    };
    let input = dir.join("input.mp4");
    assert!(command(&tools.ff)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=size=160x90:duration=2",
            "-f",
            "lavfi",
            "-i",
            "anullsrc", "-t", "2",
            "-c:v",
            "libx264",
            "-c:a",
            "aac"
        ])
        .arg(&input)
        .status()
        .unwrap()
        .success());
    for (silent, mp3) in [(true, false), (false, false), (false, true)] {
        for start in [0, 500] {
            let r = Request {
                url: String::new(),
                title: "Local test".into(),
                dir: dir.clone(),
                size: 90,
                start,
                end: 2000,
                len: 2000,
                silent,
                mp3,
            };
            let saved = tools.export_mp4(&r, &dir, &input).unwrap();
            let name = saved.strip_prefix("Saved  •  ").unwrap();
            assert_eq!(name.ends_with(" - silent.mp4"), silent);
            let probe = command(&tools.ff.with_file_name(PROBE))
                .args([
                    "-v",
                    "error",
                    "-show_entries",
                    "stream=codec_type:format=duration",
                    "-of",
                    "json",
                ])
                .arg(dir.join(name))
                .output()
                .unwrap();
            let data: Event = serde_json::from_slice(&probe.stdout).unwrap();
            let streams = data["streams"].as_array().unwrap();
            if mp3 {
                assert_eq!(streams.len(), 1);
                assert_eq!(streams[0]["codec_type"], "audio");
                assert!(name.ends_with(".mp3"));
            } else {
                assert_eq!(streams[0]["codec_type"], "video");
                assert_eq!(streams.len(), if silent { 1 } else { 2 });
                if !silent {
                    assert_eq!(streams[1]["codec_type"], "audio");
                }
            }
            let duration: f64 = data["format"]["duration"]
                .as_str()
                .unwrap()
                .parse()
                .unwrap();
            assert!((duration - (2000 - start) as f64 / 1000.).abs() < 0.1);
        }
    }
    fs::remove_dir_all(dir).unwrap();
}
