mod paint;
mod player;
use paint::*;
use windows_sys::Win32::{
    Graphics::{
        Dwm::DwmSetWindowAttribute,
        GdiPlus::{GdiplusShutdown, GdiplusStartup, GdiplusStartupInput},
    },
    System::Registry::*,
    UI::Input::KeyboardAndMouse::*,
};
const SCOPES: [(&str, Option<u64>); 7] = [
    ("Latest 10", Some(10)),
    ("Latest 25", Some(25)),
    ("Latest 50", Some(50)),
    ("Latest 100", Some(100)),
    ("Latest 200", Some(200)),
    ("Custom", None),
    ("Entire channel", Some(0)),
];

// Only the explicit entire-channel choice may send the unlimited sentinel.
fn upload_count(scope: usize, input: &str) -> Option<u64> {
    if let Some(preset) = SCOPES.get(scope)?.1 {
        return Some(preset);
    }
    let input = input.trim();
    if !input.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    input.parse::<u32>().ok().filter(|n| *n > 0).map(u64::from)
}

const DOCS: [&str; 4] = ["txt", "pdf", "docx", "md"];
unsafe fn copy_text(w: HWND, s: &str) -> bool {
    use windows_sys::Win32::System::{DataExchange::*, Memory::*};
    let data = wide(s);
    let mem = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
    if mem.is_null() {
        return false;
    }
    let dest = GlobalLock(mem) as *mut u16;
    if dest.is_null() {
        GlobalFree(mem);
        return false;
    }
    std::ptr::copy_nonoverlapping(data.as_ptr(), dest, data.len());
    GlobalUnlock(mem);
    if OpenClipboard(w) == 0 {
        GlobalFree(mem);
        return false;
    }
    let ok = EmptyClipboard() != 0 && !SetClipboardData(13, mem).is_null();
    CloseClipboard();
    if !ok {
        GlobalFree(mem);
    }
    ok
}
const FORMATS: [&str; 3] = ["MP4", "MP4 · No sound", "MP3 · Audio only"];
const TYPES: [&str; 3] = ["video", "silent", "mp3"];
const THEMES: [&str; 3] = ["System", "Light", "Dark"];
const MODES: [&str; 3] = ["Eco", "Balanced", "Performance"];
const LINK: usize = 0;
const START: usize = 1;
const END: usize = 2;
const MB: usize = 3;
const LINKS: usize = 4;
const COUNT: usize = 5;
const SEARCH: usize = 6;
const EDIT_COUNT: usize = 7;
const LOOKUP: usize = 1;
const PLAYBACK: usize = 2;
const RELEASE: usize = 3;
const MOTION_TIMER: usize = 4;
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Act {
    #[default]
    None,
    Tab(usize),
    Doc(usize),
    CopyText,
    Timed,
    PreviewText,
    More,
    Back,
    Theme,
    Settings,
    Batch,
    History,
    Scope,
    Frame,
    Sidebar,
    Clear,
    Paste,
    Quality,
    Format,
    BatchFormat,
    Pick,
    Mode(usize),
    Preset(u64),
    Reset,
    Rail,
    Size,
    Play,
    Pause,
    Seek,
    Volume,
    Full,
    Change,
    Open,
    Go,
    Close,
    Queue,
    Erase,
    File(usize),
    Prev,
    Next,
    Updates,
    CheckUpdates,
    Discord,
    Support,
    Github,
    Kofi,
    Trim,
    Motion,
    Offer,
    Install,
    Option(usize),
    Edit(usize),
}
use Act as A;
#[derive(Default)]
struct Ui {
    w: HWND,
    edits: [HWND; EDIT_COUNT],
    screen: HWND,
    font: HFONT,
    scale: f32,
    width: i32,
    height: i32,
    tab: usize,
    theme: usize,
    dark: bool,
    dialog: Act,
    menu: Act,
    anchor: Area,
    hits: Vec<(Area, Act)>,
    hover: Act,
    focus: Act,
    drag: Act,
    upper: bool,
    art: Option<Picture>,
    logo: Option<Picture>,
    icons: Option<Picture>,
    cover: Option<Picture>,
    link: [String; 4],
    doc: usize,
    timed: bool,
    raw: String,
    body: String,
    copying: bool,
    offset: usize,
    title: String,
    len: u64,
    res: Vec<u64>,
    quality: usize,
    format: usize,
    lo: u64,
    hi: u64,
    source: String,
    bytes: u64,
    mode: usize,
    files: Vec<String>,
    scope: usize,
    jobs: Vec<(u64,u64)>,
    collapsed: bool,
    navigation: Option<Picture>,
    trimming: bool,
    reduced: bool,
    transition: Option<std::time::Instant>,
    highlighted: Option<std::time::Instant>,
    history: Vec<PathBuf>,
    page: usize,
    pending: Vec<String>,
    batch_format: usize,
    note: String,
    msg: String,
    error: bool,
    position: String,
    pct: f64,
    seconds: f64,
    retry: bool,
    checking: bool,
    check_status: String,
    updates: bool,
    ready: bool,
    offered: bool,
    player: Option<player::Player>,
    playing: bool,
    cached: bool,
    pos: u64,
    volume: usize,
    full: bool,
    restore: Option<RECT>,
    started: Option<std::time::Instant>,
}
thread_local! {
 static UI:RefCell<Option<Ui>>=const{RefCell::new(None)};
 static NIGHT:Cell<bool>=const{Cell::new(false)};
}
fn system_dark() -> bool {
    unsafe {
        let mut value = 1u32;
        let mut len = 4;
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut value as *mut u32).cast(),
            &mut len,
        ) == 0
            && value == 0
    }
}
// Preserve the original index. Reveal must target the underlying history item.
fn matching_files<'a>(files: &'a [PathBuf], query: &str) -> Vec<(usize, &'a PathBuf)> {
    let query = query.trim().to_lowercase();
    files.iter().enumerate().filter(|(_, file)| {
        query.is_empty() || file.file_name().unwrap_or_default()
            .to_string_lossy().to_lowercase().contains(&query)
    }).collect()
}
fn theme_file() -> PathBuf {
    history_file().with_file_name("appearance.txt")
}
fn distinct(s: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    s.lines()
        .map(str::trim)
        .filter(|x| !x.is_empty() && seen.insert(*x))
        .take(101)
        .map(str::to_owned)
        .collect()
}
fn mb_at(t: f64) -> u64 {
    let n = 1. + 199. * t.clamp(0., 1.);
    if n <= 100. {
        n.round() as u64
    } else {
        (100. * 20f64.powf((n - 100.) / 100.)).round() as u64
    }
}
fn mb_fraction(m: u64) -> f64 {
    let n = m.clamp(1, 2000) as f64;
    ((if n <= 100. {
        n
    } else {
        100. + 100. * (n / 100.).log(20.)
    }) - 1.)
        / 199.
}
impl Ui {
    unsafe fn theme(&mut self) {
        self.dark = self.theme == 2 || self.theme == 0 && system_dark();
        NIGHT.set(self.dark);
        let flag = self.dark as i32;
        for attr in [20, 19] {
            if DwmSetWindowAttribute(self.w, attr, (&flag as *const i32).cast(), 4) >= 0 {
                break;
            }
        }
        let color = rgb(if self.dark { 0x1a1c23 } else { 0xffffff });
        DwmSetWindowAttribute(self.w, 35, (&color as *const u32).cast(), 4);
        for e in self.edits {
            InvalidateRect(e, null(), 1);
        }
    }
    unsafe fn read(&self, i: usize) -> String {
        let e = self.edits[i];
        let mut text = vec![0; GetWindowTextLengthW(e) as usize + 1];
        let n = GetWindowTextW(e, text.as_mut_ptr(), text.len() as i32);
        String::from_utf16_lossy(&text[..n as usize])
    }
    unsafe fn set(&self, i: usize, s: &str) {
        SetWindowTextW(self.edits[i], wide(s).as_ptr());
    }
    unsafe fn range(&mut self, a: u64, b: u64) {
        self.lo = a;
        self.hi = b;
        self.set(START, &clock(a));
        self.set(END, &if b > 0 { clock(b) } else { String::new() });
    }
    unsafe fn valid(&mut self) -> bool {
        if let (Some(a), Some(b)) = (time(&self.read(START)), time(&self.read(END))) {
            if a < b && b <= self.len {
                self.range(a, b);
                return true;
            }
        }
        self.fail("Choose a start before the end, within the video length.");
        false
    }
    fn fail(&mut self, msg: &str) {
        self.error = true;
        self.msg = msg.into();
    }
    unsafe fn refresh_jobs(&mut self, restore: bool) {
        self.jobs.clear();
        if self.tab != 1 { return; }
        if let Some(ch) = transcripts::channel(&self.link[1]) {
            self.jobs = DIR.with_borrow(|base| transcripts::unfinished(&transcripts::folder(&ch,base)));
            if restore {
                if let Some(&(goal,_)) = self.jobs.first() {
                    self.scope = SCOPES.iter().position(|s| s.1 == Some(goal))
                        .unwrap_or_else(|| SCOPES.iter().position(|s| s.1.is_none()).unwrap());
                    if SCOPES[self.scope].1.is_none() {
                        self.set(COUNT,&goal.to_string());
                    }
                }
            }
        }
    }

    unsafe fn current_job(&self) -> Option<(u64,u64)> {
        let n = upload_count(self.scope,&self.read(COUNT))?;
        self.jobs.iter().copied().find(|job| job.0 == n)
    }

    unsafe fn changed(&mut self) {
        if self.tab == 2 {
            return;
        }
        KillTimer(self.w, LOOKUP);
        self.release();
        self.cached = false;
        self.len = 0;
        self.cover = None;
        *INFO.lock().unwrap() = None;
        self.res.clear();
        self.quality = 0;
        self.format = 0;
        self.range(0, 0);
        if self.tab == 1 {
            self.set(START, "");
        }
        self.msg.clear();
        self.files.clear();
        let s = self.read(LINK);
        if self.tab == 0 && exports::photo(&s).is_some() {
            self.tab = 3;
            self.link[0].clear();
        }
        if (self.tab == 1 || (self.tab == 0 && transcripts::channel(&s).is_some()))
            && s != self.link[1]
        {
            self.raw.clear();
            self.body.clear();
            self.offset = 0;
        }
        if self.tab == 0 && (s.trim().starts_with('@') || transcripts::channel(s.trim()).is_some())
        {
            self.tab = 1;
            self.link[0].clear();
        }
        self.link[self.tab] = s;
        self.refresh_jobs(true);
        if self.tab == 0 && url(&self.link[0]).is_some() {
            SetTimer(self.w, LOOKUP, 650, None);
        }
    }
    unsafe fn release(&mut self) {
        KillTimer(self.w, PLAYBACK);
        KillTimer(self.w, RELEASE);
        self.playing = false;
        self.player = None;
        self.pos = 0;
        ShowWindow(self.screen, SW_HIDE);
        if self.full {
            self.toggle_full();
        }
    }
    unsafe fn toggle_full(&mut self) {
        self.full = !self.full;
        PostMessageW(self.w, WM_APP + 4, 0, 0);
    }
    unsafe fn pause(&mut self) {
        if let Some(p) = &self.player {
            p.pause();
            self.playing = false;
            KillTimer(self.w, PLAYBACK);
            SetTimer(self.w, RELEASE, 60000, None);
        }
    }
    unsafe fn play(&mut self, from: u64) {
        if self.player.is_none() {
            self.player = player::Player::open(self.screen, &temp().join("preview.mp4"));
        }
        if let Some(p) = &self.player {
            p.volume(self.volume as f32 / 100.);
            if p.seek(from) && p.play() {
                self.playing = true;
                self.pos = from;
                self.started = Some(std::time::Instant::now());
                KillTimer(self.w, RELEASE);
                SetTimer(self.w, PLAYBACK, 35, None);
                return;
            }
        }
        self.release();
        self.fail("Windows could not play this preview. You can still save the file.");
    }
    unsafe fn tick(&mut self) -> bool {
        if !self.playing {
            return false;
        }
        let Some(p) = self.player.as_ref() else {
            return false;
        };
        let pos = p.position().unwrap_or(self.pos);
        let done = pos >= self.hi
            || p.ended() && self.started.is_some_and(|t| t.elapsed().as_millis() > 500);
        let repaint = done || pos / 500 != self.pos / 500;
        self.pos = pos;
        if done {
            self.pause();
        }
        repaint
    }
    unsafe fn offer(&mut self) {
        if !BUSY.get()
            && self.ready
            && !self.offered
            && self.dialog == A::None
            && self.menu == A::None
        {
            self.offered = true;
            self.pause();
            self.dialog = A::Offer;
            self.focus = A::Close;
        }
    }
    unsafe fn receive(&mut self, v: Value) {
        if v.get("dir").is_some() { self.refresh_jobs(true); }
        if v["done"] == true { self.refresh_jobs(false); }
        if let Some(pct) = v["transcriptProgress"].as_f64() { self.pct = pct; }
        if let Some(s) = v["sourceFile"].as_str() {
            self.source = s.into();
            self.bytes = v["bytes"].as_u64().unwrap_or(0);
            self.msg.clear();
        }
        if let Some(status) = v["checked"].as_str() {
            self.checking = false;
            self.check_status = status.into();
        }
        if let Some(on) = v["updates"].as_bool() {
            self.updates = on;
        }
        if let Some(ready) = v["ready"].as_bool() {
            self.ready = ready;
            if !ready {
                self.offered = false;
                if self.dialog == A::Offer {
                    self.dialog = A::None;
                }
            }
        }
        if let Some(h) = v["history"].as_array() {
                self.history = h
                    .iter()
                    .filter_map(|s| s.as_str().map(PathBuf::from))
                    .take(100)
                    .collect();
                self.page = 0;
        }
        if v["missing"] == true {
            self.note = "File moved or deleted.".into();
        } else if v["revealError"] == true {
            self.note = "Could not open Explorer.".into();
        }
        if let Some(s) = v["saved"].as_str() {
            if self.files.len() >= 5 {
                self.files.remove(0);
            }
            self.files.push(format!("{s}.txt"));
        }
        if let Some(s) = v["position"].as_str() {
            self.position = format!("{s}  ·  ");
        }
        if v["encoding"] == true {
            self.seconds = v["seconds"].as_f64().unwrap_or(0.);
            self.retry = v["retry"].as_u64().unwrap_or(0) > 0;
        }
        if let Some(s) = v["status"].as_str() {
            self.msg = if let Some(n) = s.strip_prefix("out_time_us=") {
                if self.seconds > 0. {
                    self.pct =
                        (n.parse::<f64>().unwrap_or(0.) / self.seconds / 10000.).clamp(0., 100.);
                    format!(
                        "{}Compressing  ·  {:.0}%",
                        if self.retry {
                            "Adjusting size  ·  "
                        } else {
                            ""
                        },
                        self.pct
                    )
                } else {
                    "Finishing export…".into()
                }
            } else {
                if let Some((a, _)) = s.split_once('%') {
                    self.pct = a
                        .split_whitespace()
                        .last()
                        .and_then(|n| n.parse().ok())
                        .unwrap_or(0.);
                }
                format!(
                    "{}{}",
                    self.position,
                    s.trim_start_matches("[download]").trim()
                )
            };
        }
        if v["done"] == true {
            self.error = v.get("error").is_some();
            self.msg = v["error"]
                .as_str()
                .or(v["message"].as_str())
                .unwrap_or("")
                .into();
            if let Some(body) = v["body"].as_str() {
                self.raw = v["raw"].as_str().unwrap_or("").into();
                self.body = body.into();
                self.offset = 0;
                if self.copying {
                    if copy_text(self.w, body) {
                        self.msg = "Transcript copied to clipboard.".into()
                    } else {
                        self.fail("Clipboard is busy. Try Copy again.")
                    }
                }
            }
            self.copying = false;
            if let Some(failed) = v["failed"].as_array() {
                let retry = failed
                    .iter()
                    .filter_map(|x| self.pending.get(x.as_u64()?.checked_sub(1)? as usize))
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\r\n");
                self.set(LINKS, &retry);
            }
            self.pending.clear();
            if let Some(i) = v.get("info") {
                self.title = i["title"].as_str().unwrap_or("").into();
                self.len = i["len"].as_u64().unwrap_or(0);
                self.res = serde_json::from_value(i["res"].clone()).unwrap_or_default();
                self.quality = 0;
                self.range(0, self.len);
                if i["cover"] == true {
                    self.cover = fs::read(temp().join("cover"))
                        .ok()
                        .map(|b| Picture::load(&b))
                        .filter(|p| p.valid());
                }
            }
            if v["play"] == true {
                self.cached = true;
                self.play(self.lo);
                if self.dialog != A::None {
                    self.pause();
                }
            }
        }
        self.offer();
    }
    unsafe fn run(&mut self, v: Value, message: &str) {
        KillTimer(self.w, LOOKUP);
        self.focus = A::None;
        SetFocus(self.w);
        self.error = false;
        self.msg = message.into();
        self.pct = 0.;
        self.seconds = 0.;
        self.position.clear();
        handle(v);
    }
    unsafe fn capture(&mut self, ext: &str) {
        self.copying = ext == "copy";
        self.run(json!({"op":"transcript","link":self.link[1],"ext":ext,"timed":self.timed,"raw":self.raw}),if self.raw.is_empty(){"Looking for captions…"}else{"Preparing transcript…"});
    }
    unsafe fn go(&mut self) {
        if self.tab == 2 {
            if self.source.is_empty() {
                notify(json!({"op":"chooseVideo"}));
                return;
            }
            let mb = self.read(MB).parse::<u64>().unwrap_or(0);
            if !(1..=2000).contains(&mb) || self.bytes <= mb * 1000000 {
                return;
            }
            self.run(
                json!({"op":"compress","mode":MODES[self.mode].to_lowercase(),"mb":mb}),
                "Reading video…",
            );
            return;
        }
        let s = self.link[self.tab].trim().to_owned();
        if s.is_empty() {
            self.fail("Paste a link first.");
            ShowWindow(self.edits[LINK], SW_SHOWNA);
            SetFocus(self.edits[LINK]);
            return;
        }
        if self.tab == 3 {
            self.run(json!({"op":"slides","link":s}), "Finding slideshow images…");
        } else if self.tab == 1 && transcripts::channel(&s).is_none() {
            self.capture(DOCS[self.doc]);
        } else if self.tab == 1 {
            let Some(limit) = upload_count(self.scope, &self.read(COUNT)) else {
                self.fail("Enter a whole number greater than zero for the number of transcripts.");
                self.focus_count();
                return;
            };
            self.files.clear();
            self.run(json!({"op":"channel","link":s,"limit":limit}), "Finding channel videos…");
        } else if self.len == 0 {
            self.run(
                json!({"op":"inspect","link":s}),
                "Looking up video details…",
            );
        } else if self.valid() {
            self.run(json!({"op":"download","link":s,"size":self.res.get(self.quality),"start":clock(self.lo),"end":clock(self.hi),"format":TYPES[self.format]}),"Starting your download…");
        }
    }

    unsafe fn focus_count(&mut self) {
        let field = self.edits[COUNT];
        ShowWindow(field, SW_SHOWNA);
        SetFocus(field);
        SendMessageW(field, windows_sys::Win32::UI::Controls::EM_SETSEL, 0, -1);
    }

    unsafe fn animate(&mut self) {
        if self.reduced { return; }
        self.transition = Some(std::time::Instant::now());
        SetTimer(self.w, MOTION_TIMER, 16, None);
    }
    unsafe fn activate(&mut self, a: Act) {
        if BUSY.get()
            && !matches!(
                a,
                A::Go
                    | A::Open
                    | A::Theme
                    | A::Option(_)
                    | A::Settings
                    | A::Motion
                    | A::Updates
                    | A::CheckUpdates
                    | A::Discord
                    | A::Close
                    | A::Pause
                    | A::Full
                    | A::Volume
            )
        {
            return;
        }
        self.focus = A::None;
        let menu = self.menu;
        self.menu = A::None;
        if menu != A::None && !matches!(a, A::Option(_)) {
            self.offer();
            return;
        }
        match a {
            A::Doc(i) => self.doc = i,
            A::Timed => {
                self.timed = !self.timed;
                if !self.raw.is_empty() {
                    self.capture("preview")
                }
            }
            A::CopyText => self.capture("copy"),
            A::PreviewText => self.capture("preview"),
            A::More => self.offset += 6,
            A::Back => self.offset = self.offset.saturating_sub(6),
            A::Tab(t) if self.tab != t => {
                KillTimer(self.w, LOOKUP);
                self.release();
                if self.tab == 0 && url(&self.link[0]).is_some() {
                    if t == 1 && self.link[1] != self.link[0] {
                        self.raw.clear();
                        self.body.clear();
                        self.offset = 0;
                        self.link[1] = self.link[0].clone();
                    } else if t == 3 && self.link[0].contains("tiktok.com/") {
                        self.link[3] = self.link[0].clone();
                    }
                }
                self.tab = t;
                self.animate();
                self.msg.clear();
                if t != 2 {
                    self.set(LINK, &self.link[t]);
                    if t != 0 || self.len == 0 {
                        self.changed();
                    }
                }
            }
            A::Sidebar => {self.collapsed = !self.collapsed; self.animate();},
            A::Trim => {
                self.trimming = !self.trimming;
                if !self.trimming && self.len>0 { self.activate(A::Reset); }
                self.animate();
            }
            A::Motion => {
                self.reduced = !self.reduced;
                let path = theme_file().with_file_name("reduce-motion.txt");
                let _ = fs::create_dir_all(path.parent().unwrap());
                let _ = fs::write(path, if self.reduced { "on" } else { "off" });
            }
            A::Kofi => handle(json!({"op":"kofi"})),
            A::Github => handle(json!({"op":"github"})),
            A::Scope | A::Theme | A::Quality | A::Format | A::BatchFormat => {
                if let Some((r, _)) = self.hits.iter().find(|h| h.1 == a) {
                    self.anchor = *r;
                    self.menu = a;
                    self.focus = A::Option(0);
                }
            }
            A::Option(i) => match menu {
                A::Scope if i < SCOPES.len() => {
                    self.scope = i;
                    self.msg.clear();
                    if SCOPES[i].1.is_none() {
                        self.focus_count();
                    }
                },
                A::Theme if i < 3 => {
                    self.theme = i;
                    self.theme();
                    let path = theme_file();
                    let _ = fs::create_dir_all(path.parent().unwrap());
                    if fs::write(path, THEMES[i]).is_err() {
                        self.fail("Could not save your appearance preference.");
                    }
                }
                A::Quality if i < self.res.len() => self.quality = i,
                A::Format if i < 3 => self.format = i,
                A::BatchFormat if i < 3 => self.batch_format = i,
                _ => {}
            },
            A::Settings | A::Support | A::Batch | A::History => {
                if a==A::History {self.page=0;}
                self.dialog = a;
                self.animate();
                self.note.clear();
                self.focus = A::Close;
                self.pause();
                if a == A::History {
                    handle(json!({"op":"history"}));
                }
            }
            A::Close => {
                self.note.clear();
                self.dialog = A::None;
            }
            A::Clear | A::Paste => {
                self.set(LINK, "");
                ShowWindow(self.edits[LINK], SW_SHOWNA);
                SetFocus(self.edits[LINK]);
                if a == A::Paste {
                    SendMessageW(self.edits[LINK], WM_PASTE, 0, 0);
                }
                self.changed();
                if a == A::Paste && self.read(LINK).is_empty() {
                    self.fail("Copy a link first, or press Ctrl+V.");
                }
            }
            A::Pick => notify(json!({"op":"chooseVideo"})),
            A::Mode(n) => self.mode = n,
            A::Preset(n) => {
                self.set(MB, &n.to_string());
                self.msg.clear();
            }
            A::Frame if self.cached && self.player.is_some() => {
                if self.playing {
                    self.pos = self.player.as_ref().and_then(|p| p.position()).unwrap_or(self.pos);
                    self.pause();
                }
                let ms = self.pos.min(self.len.saturating_sub(1));
                self.run(json!({"op":"frame","ms":ms,"link":self.link[0].trim()}), "Reading the full-resolution frame near the playhead…");
            }
            A::Play if self.valid() => {
                if self.cached {
                    self.play(self.lo)
                } else {
                    self.run(
                        json!({"op":"preview","link":self.link[0].trim()}),
                        "Preparing a temporary preview…",
                    );
                }
            }
            A::Pause => {
                if self.playing {
                    self.pause()
                } else {
                    self.play(if self.pos >= self.hi || self.pos < self.lo {
                        self.lo
                    } else {
                        self.pos
                    })
                }
            }
            A::Full => self.toggle_full(),
            A::Change => notify(json!({"op":"browse"})),
            A::Open => handle(json!({"op":"open","channel":if self.tab==1{&self.link[1]}else{""}})),
            A::Go if BUSY.get() => {
                CANCEL.store(true, SeqCst);
                self.msg = "Cancelling…".into();
            }
            A::Go => self.go(),
            A::Queue => {
                self.pending = distinct(&self.read(LINKS));
                if !(1..=100).contains(&self.pending.len()) {
                    self.note = "Enter 1–100 different links.".into();
                    return;
                }
                self.dialog = A::None;
                self.run(
                    json!({"op":"batch","links":self.pending,"format":TYPES[self.batch_format]}),
                    "Starting batch…",
                );
            }
            A::Erase => handle(json!({"op":"clearHistory"})),
            A::File(i) => {
                if let Some(p) = self.history.get(i) {
                    self.note.clear();
                    handle(json!({"op":"reveal","path":p}))
                }
            }
            A::Prev => self.page = self.page.saturating_sub(1),
            A::Next => self.page += 1,
            A::Updates => handle(json!({"op":"updates","on":!self.updates})),
            A::CheckUpdates => {
                self.checking = true;
                self.check_status.clear();
                #[cfg(not(any(feature = "store", feature = "private")))]
                update::check(true);
            }
            A::Discord => handle(json!({"op":"discord"})),
            A::Offer => {
                self.offered = false;
                self.dialog = A::None;
            }
            A::Install => {
                self.dialog = A::None;
                notify(json!({"op":"installUpdate"}));
            }
            A::Edit(i) => {
                ShowWindow(self.edits[i], SW_SHOWNA);
                SetFocus(self.edits[i]);
            }
            A::Reset => {
                self.range(0, self.len);
                self.pause();
                if let Some(p) = &self.player {
                    p.seek(0);
                    self.pos = 0;
                }
                self.msg.clear();
            }
            _ => {}
        }
        self.offer();
    }
    unsafe fn slide(&mut self, x: i32, first: bool) {
        let Some(([left, _, w, _], _)) = self.hits.iter().find(|h| h.1 == self.drag).copied()
        else {
            return;
        };
        let t = ((x - left - 9) as f64 / (w - 18).max(1) as f64).clamp(0., 1.);
        let n = (self.len as f64 * t).round() as u64;
        match self.drag {
            A::Rail if self.len > 0 => {
                if first {
                    self.upper = n > self.lo + (self.hi - self.lo) / 2;
                    self.pause();
                }
                if self.upper {
                    self.range(self.lo, n.max(self.lo + 1));
                } else {
                    self.range(n.min(self.hi - 1), self.hi);
                }
                self.pos = if self.upper { self.hi } else { self.lo };
                if let Some(p) = &self.player {
                    p.seek(self.pos);
                }
            }
            A::Size => self.set(MB, &mb_at(t).to_string()),
            A::Seek => {
                self.pos = n;
                if let Some(p) = &self.player {
                    p.seek(n);
                }
            }
            A::Volume => {
                self.volume = (100. * t).round() as usize;
                if let Some(p) = &self.player {
                    p.volume(t as f32);
                }
            }
            _ => {}
        }
        self.msg.clear();
    }
    fn at(&self, p: (i32, i32)) -> Act {
        self.hits
            .iter()
            .rev()
            .find(|h| inside(h.0, p))
            .map_or(A::None, |h| h.1)
    }
    unsafe fn key(&mut self, key: u32) -> bool {
        let cur = GetFocus();
        let edit = self.edits.iter().position(|&e| e == cur);
        match key {
            86 if edit.is_none()
                && self.tab != 2
                && self.dialog == A::None
                && self.menu == A::None
                && !self.full
                && GetKeyState(VK_CONTROL as i32) < 0 =>
            {
                self.activate(A::Paste)
            }
            9 => {
                let current = edit.map_or(self.focus, A::Edit);
                let n = self.hits.len();
                if n > 0 {
                    let back = GetKeyState(VK_SHIFT as i32) < 0;
                    let i = self
                        .hits
                        .iter()
                        .position(|h| h.1 == current)
                        .unwrap_or(if back { 0 } else { n - 1 });
                    self.focus = self.hits[(i + if back { n - 1 } else { 1 }) % n].1;
                    if let A::Edit(j) = self.focus {
                        ShowWindow(self.edits[j], SW_SHOWNA);
                        SetFocus(self.edits[j]);
                    } else {
                        SetFocus(self.w);
                    }
                }
            }
            27 => {
                if self.menu != A::None {
                    self.menu = A::None;
                    self.focus = A::None;
                    self.offer();
                } else if self.dialog != A::None {
                    self.activate(A::Close)
                } else if self.full {
                    self.toggle_full()
                } else {
                    return false;
                }
            }
            13 | 32
                if edit.is_none()
                    && self.focus != A::None
                    && self.hits.iter().any(|h| h.1 == self.focus) =>
            {
                self.activate(self.focus)
            }
            13 if !self.full
                && edit != Some(SEARCH)
                && edit != Some(LINKS)
                && self.dialog == A::None
                && self.menu == A::None
                && !BUSY.get() =>
            {
                self.go()
            }
            32 if self.dialog == A::None
                && self.menu == A::None
                && edit.is_none()
                && self.player.is_some() =>
            {
                self.activate(A::Pause)
            }
            38 | 40 if self.menu != A::None => {
                let n = if self.menu == A::Scope { SCOPES.len() } else if self.menu == A::Quality {
                    self.res.len()
                } else {
                    3
                };
                if n > 0 {
                    let i = if let A::Option(i) = self.focus { i } else { 0 };
                    self.focus = A::Option((i + if key == 38 { n - 1 } else { 1 }) % n);
                }
            }
            37..=40 if edit.is_none() => {
                let plus = key == 38 || key == 39;
                match self.focus {
                    A::Size => {
                        let n = self.read(MB).parse::<i32>().unwrap_or(19).clamp(1, 2000);
                        self.set(
                            MB,
                            &(n + if plus { 1 } else { -1 }).clamp(1, 2000).to_string(),
                        );
                    }
                    A::Rail if self.len > 0 => {
                        let upper = GetKeyState(VK_SHIFT as i32) < 0;
                        let n = if upper { self.hi } else { self.lo };
                        let n = if plus {
                            (n + 100).min(self.len)
                        } else {
                            n.saturating_sub(100)
                        };
                        if upper {
                            self.range(self.lo, n.max(self.lo + 1))
                        } else {
                            self.range(n.min(self.hi - 1), self.hi)
                        }
                    }
                    _ => return false,
                }
            }
            _ => return false,
        }
        true
    }
}
include!("layout.rs");

unsafe fn with_ui(f: impl FnOnce(&mut Ui)) {
    UI.with(|cell| {
        if let Ok(mut state) = cell.try_borrow_mut() {
            if let Some(ui) = state.as_mut() {
                f(ui);
            }
        }
    });
}
unsafe extern "system" fn procwin(w: HWND, m: u32, a: usize, b: isize) -> isize {
    if m == WM_APP + 1 {
        let event = EVENTS.lock().unwrap().pop_front();
        let Some(e) = event else { return 0 };
        if e.get("op").is_some() {
            handle(e);
        } else {
            if e["done"] == true {
                BUSY.set(false);
                if CLOSING.get() {
                    DestroyWindow(w);
                    return 0;
                }
            }
            with_ui(|u| u.receive(e));
        }
        InvalidateRect(w, null(), 0);
        return 0;
    }
    if m == WM_APP + 2 {
        notify(json!({"ready":update::ready()}));
        return 0;
    }
    if m == WM_APP + 4 {
        let mut rect = std::mem::zeroed::<RECT>();
        GetWindowRect(w, &mut rect);
        let mut full = false;
        with_ui(|u| {
            full = u.full;
            if full {
                u.restore = Some(rect);
            } else if let Some(r) = u.restore.take() {
                rect = r;
            }
        });
        if full {
            let mut monitor: MONITORINFO = std::mem::zeroed();
            monitor.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut monitor);
            rect = monitor.rcMonitor;
        }
        SetWindowLongW(
            w,
            GWL_STYLE,
            (WS_VISIBLE | WS_CLIPCHILDREN | if full { WS_POPUP } else { WS_OVERLAPPEDWINDOW })
                as i32,
        );
        SetWindowPos(
            w,
            null_mut(),
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            SWP_FRAMECHANGED | SWP_NOZORDER,
        );
        return 0;
    }
    match m {
        WM_GETMINMAXINFO => {
            let mm = &mut *(b as *mut MINMAXINFO);
            mm.ptMinTrackSize = POINT { x: 620, y: 490 };
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let dc = a as HDC;
            let dark = NIGHT.get();
            let bg = rgb(if dark { 0x1a1c23 } else { 0xffffff });
            SetBkColor(dc, bg);
            SetTextColor(dc, rgb(if dark { 0xf6f7fb } else { 0x172038 }));
            SetDCBrushColor(dc, bg);
            return GetStockObject(DC_BRUSH) as isize;
        }
        WM_PAINT | WM_PRINTCLIENT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = if m == WM_PAINT {
                BeginPaint(w, &mut ps)
            } else {
                a as HDC
            };
            let mut r = std::mem::zeroed::<RECT>();
            GetClientRect(w, &mut r);
            if r.right > 0 && r.bottom > 0 {
                with_ui(|u| {
                    let scale = (GetDpiForWindow(w) as f32 / 96.)
                        .min(r.right as f32 / 740.)
                        .min(r.bottom as f32 / 672.);
                    if u.scale != scale {
                        u.scale = scale;
                        let old = u.font;
                        u.font = font(px(14, scale), false);
                        for e in u.edits {
                            SendMessageW(e, WM_SETFONT, u.font as usize, 1);
                        }
                        if !old.is_null() {
                            DeleteObject(old);
                        }
                    }
                    u.width = px(r.right, 1. / scale);
                    u.height = px(r.bottom, 1. / scale);
                    let mut c = Canvas::new(dc, r.right, r.bottom, scale, u.dark);
                    u.draw(&mut c);
                    BitBlt(dc, 0, 0, r.right, r.bottom, c.dc, 0, 0, SRCCOPY);
                });
            }
            if m == WM_PAINT {
                EndPaint(w, &ps);
            }
            return 0;
        }
        WM_COMMAND => {
            let id = a & 65535;
            let code = a >> 16;
            if (100..100 + EDIT_COUNT).contains(&id) {
                with_ui(|u| {
                    let i = id - 100;
                    if code == EN_CHANGE as usize && !BUSY.get() {
                        if i == SEARCH {u.page=0;} else if i == LINK {
                            u.changed();
                        } else if i == START && u.tab == 1 {
                            u.offset = 0;
                        } else if i == MB || i == COUNT {
                            u.msg.clear();
                        }
                    }
                    if code == EN_SETFOCUS as usize {
                        u.focus = A::Edit(i);
                    }
                    if code == EN_KILLFOCUS as usize
                        && (i == START || i == END)
                        && u.len > 0
                        && !BUSY.get()
                        && u.valid()
                    {
                        u.msg.clear();
                        u.pause();
                        u.pos = if i == START { u.lo } else { u.hi };
                        if let Some(p) = &u.player {
                            p.seek(u.pos);
                        }
                    }
                    InvalidateRect(w, null(), 0);
                });
            }
            return 0;
        }
        WM_SETTINGCHANGE | WM_THEMECHANGED => {
            with_ui(|u| u.theme());
            InvalidateRect(w, null(), 0);
        }
        WM_SIZE => {
            if a != SIZE_MINIMIZED as usize {
                InvalidateRect(w, null(), 0);
            }
            return 0;
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
            with_ui(|u| {
                let p = (
                    px(b as i16 as i32, 1. / u.scale),
                    px((b >> 16) as i16 as i32, 1. / u.scale),
                );
                let act = u.at(p);
                if m == WM_MOUSEMOVE && u.drag == A::None && act == u.hover {
                    return;
                }
                if m == WM_LBUTTONUP && u.drag == A::None {
                    return;
                }
                if act != u.hover && !u.reduced && u.drag == A::None {
                    u.highlighted = Some(std::time::Instant::now());
                    SetTimer(u.w, MOTION_TIMER, 16, None);
                }
                u.hover = act;
                if m == WM_LBUTTONDOWN {
                    if matches!(GetFocus(),e if e==u.edits[START]||e==u.edits[END])
                        && u.len > 0
                        && !BUSY.get()
                        && u.valid()
                    {
                        let end = GetFocus() == u.edits[END];
                        u.pause();
                        u.pos = if end { u.hi } else { u.lo };
                        if let Some(p) = &u.player {
                            p.seek(u.pos);
                        }
                    }
                    if !matches!(act, A::Edit(_)) {
                        SetFocus(w);
                    }
                    if matches!(act, A::Rail | A::Size | A::Seek | A::Volume) {
                        u.drag = act;
                        SetCapture(w);
                        u.slide(p.0, true);
                    } else {
                        u.activate(act);
                    }
                } else if m == WM_LBUTTONUP {
                    u.drag = A::None;
                    ReleaseCapture();
                } else if u.drag != A::None {
                    u.slide(p.0, false);
                }
                InvalidateRect(w, null(), 0);
            });
            return 0;
        }
        WM_CAPTURECHANGED => {
            with_ui(|u| u.drag = A::None);
            return 0;
        }
        WM_TIMER => {
            with_ui(|u| {
                match a {
                    MOTION_TIMER => {
                        if u.reduced || (u.transition.is_none_or(|t| t.elapsed().as_millis() >= 230) && u.highlighted.is_none_or(|t|t.elapsed().as_millis()>=155)) {
                            KillTimer(w,MOTION_TIMER);
                            u.transition = None;
                            u.highlighted = None;
                        }
                    }
                    LOOKUP => {
                        KillTimer(w, LOOKUP);
                        if u.tab == 0
                            && u.dialog == A::None
                            && u.menu == A::None
                            && !BUSY.get()
                            && u.len == 0
                            && url(&u.link[0]).is_some()
                        {
                            u.go();
                        }
                    }
                    PLAYBACK => {
                        if !u.tick() {
                            return;
                        }
                    }
                    RELEASE => {
                        if !u.playing {
                            u.release()
                        }
                    }
                    _ => return,
                }
                InvalidateRect(w, null(), 0);
            });
            return 0;
        }
        WM_CLOSE if BUSY.get() => {
            CLOSING.set(true);
            CANCEL.store(true, SeqCst);
            status("Cleaning up…");
            return 0;
        }
        WM_CLOSE => {
            with_ui(|u| u.release());
            DestroyWindow(w);
            return 0;
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(w, m, a, b)
}
unsafe fn native_loop(w: HWND) -> R<()> {
    let mut token = 0;
    let mut init: GdiplusStartupInput = std::mem::zeroed();
    init.GdiplusVersion = 1;
    if GdiplusStartup(&mut token, &init, null_mut()) != 0 {
        return Err("Windows graphics initialization failed.".into());
    }
    // Register the bundled typeface for this process only.
    for font_bytes in [include_bytes!("../assets/Inter-Regular.ttf").as_slice(),include_bytes!("../assets/Inter-SemiBold.ttf").as_slice()] {
        let mut count=0;
        AddFontMemResourceEx(font_bytes.as_ptr().cast(),font_bytes.len() as u32,null_mut(),&mut count);
    }
    let mut effects=1i32;
    SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION,0,(&mut effects as *mut i32).cast(),0);
    let mut u = Ui {
        reduced: fs::read_to_string(theme_file().with_file_name("reduce-motion.txt")).map(|v|v=="on").unwrap_or(effects==0),
        collapsed: true,
        navigation: Some(Picture::load(include_bytes!("../assets/navigation.png"))),
        w,
        history: history(),
        mode: 1,
        volume: 100,
        updates: update::enabled(),
        theme: fs::read_to_string(theme_file())
            .ok()
            .and_then(|s| THEMES.iter().position(|&x| x == s))
            .unwrap_or(0),
        art: Some(Picture::load(include_bytes!("../assets/lake.png"))),
        logo: Some(Picture::load(include_bytes!("../assets/badge256.png"))),
        icons: Some(Picture::load(include_bytes!("../assets/icons.png"))),
        msg: "Save videos you own or have permission to download.".into(),
        ..Default::default()
    };
    for i in 0..=EDIT_COUNT {
        let style = match i {
            EDIT_COUNT => WS_CLIPSIBLINGS,
            COUNT => ES_NUMBER as u32 | ES_AUTOHSCROLL as u32,
            LINKS => {
                ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | ES_WANTRETURN as u32 | WS_VSCROLL
            }
            _ => ES_AUTOHSCROLL as u32,
        };
        let child = CreateWindowExW(
            0,
            wide(if i == EDIT_COUNT { "STATIC" } else { "EDIT" }).as_ptr(),
            null(),
            WS_CHILD | style,
            0,
            0,
            1,
            1,
            w,
            (100 + i) as HMENU,
            GetModuleHandleW(null()),
            null(),
        );
        if child.is_null() {
            return Err("Could not create Windows controls.".into());
        }
        if i == EDIT_COUNT {
            u.screen = child;
        } else {
            u.edits[i] = child;
            SendMessageW(
                child,
                windows_sys::Win32::UI::Controls::EM_SETLIMITTEXT,
                if i == LINKS {
                    500000
                } else if i == MB {
                    5
                } else {
                    8192
                },
                0,
            );
        }
    }
    u.set(MB, "19");
    u.set(START, "0:00");
    u.theme();
    UI.replace(Some(u));
    ShowWindow(w, SW_SHOW);
    UpdateWindow(w);
    #[cfg(not(any(feature = "store", feature = "private")))]
    update::start(update::enabled());
    let mut msg: MSG = std::mem::zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        if msg.message == WM_KEYDOWN && (msg.hwnd == w || IsChild(w, msg.hwnd) != 0) {
            let mut consumed = false;
            with_ui(|u| {
                consumed = u.key(msg.wParam as u32);
                if msg.wParam == 65
                    && GetKeyState(VK_CONTROL as i32) < 0
                    && u.edits.contains(&msg.hwnd)
                {
                    SendMessageW(msg.hwnd, windows_sys::Win32::UI::Controls::EM_SETSEL, 0, -1);
                    consumed = true;
                }
            });
            if consumed {
                InvalidateRect(w, null(), 0);
                continue;
            }
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    if let Some(u) = UI.take() {
        DeleteObject(u.font);
        drop(u);
    }
    GdiplusShutdown(token);
    Ok(())
}

#[cfg(test)]
mod native_tests {
    use super::*;
    #[test]
    fn upload_choices() {
        let custom = SCOPES.iter().position(|s| s.1.is_none()).unwrap();
        assert_eq!(upload_count(custom,"37"), Some(37));
        assert_eq!(upload_count(custom,"1"), Some(1));
        for bad in ["","0","-3","3.7","37a","99999999999999"] {
            assert_eq!(upload_count(custom,bad), None);
        }
        assert_eq!(upload_count(0,"37"), Some(10));
        assert_eq!(upload_count(SCOPES.len()-1,"37"), Some(0));
    }

    #[test]
    fn history_filter_keeps_original_indices() {
        let paths = [PathBuf::from("a.png"), PathBuf::from("B.MP4"), PathBuf::from("c.mp4")];
        assert_eq!(matching_files(&paths, " .mp4 "), vec![(1, &paths[1]), (2, &paths[2])]);
        assert!(matching_files(&paths, "missing").is_empty());
        assert_eq!(matching_files(&paths, "").len(), paths.len());
    }

    #[test]
    fn disabling_trim_restores_the_whole_video() {
        let mut ui = Ui { reduced: true, trimming: true, len: 20_000, lo: 600, hi: 3_000, ..Default::default() };
        unsafe {ui.activate(A::Trim);}
        assert!(!ui.trimming);
        assert_eq!((ui.lo,ui.hi),(0,20_000));
    }

    #[test]
    fn slider_roundtrips_all_limits() {
        assert_eq!(mb_at(0.), 1);
        assert_eq!(mb_at(1.), 2000);
        for n in 1..=2000 {
            assert_eq!(mb_at(mb_fraction(n)), n);
        }
    }
    #[test]
    fn batch_skips_duplicates_preserves_order_and_detects_overflow() {
        assert_eq!(distinct(" a \r\n b\na\n \n"), ["a", "b"]);
        assert_eq!(
            distinct(&(0..500).map(|i| format!("{i}\n")).collect::<String>()).len(),
            101
        );
    }
    #[test]
    fn update_waits_for_idle_and_respects_later() {
        unsafe {
            let mut ui = Ui {
                ready: true,
                ..Default::default()
            };
            BUSY.set(true);
            ui.offer();
            assert_eq!(ui.dialog, A::None);
            BUSY.set(false);
            ui.offer();
            assert_eq!(ui.dialog, A::Offer);
            ui.activate(A::Close);
            ui.offer();
            assert_eq!(ui.dialog, A::None);
            ui.activate(A::Offer);
            assert_eq!(ui.dialog, A::Offer);
        }
    }
    #[test]
    fn rail_does_not_invert_trim() {
        unsafe {
            let mut ui = Ui {
                len: 24000,
                lo: 0,
                hi: 24000,
                drag: A::Rail,
                hits: vec![([0, 0, 118, 32], A::Rail)],
                ..Default::default()
            };
            ui.slide(34, true);
            assert_eq!((ui.lo, ui.hi), (6000, 24000));
            ui.slide(84, true);
            assert_eq!((ui.lo, ui.hi), (6000, 18000));
            ui.slide(-10, false);
            assert_eq!(ui.hi, 6001);
        }
    }
}
