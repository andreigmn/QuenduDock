use eframe::egui::{self as eg, *};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{Receiver, Sender},
    thread,
    time::{Duration, Instant},
};
#[path = "../src/consent.rs"]
mod consent;
mod draw;
pub mod updater;
mod player;
use player::Player;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const FORMATS: [&str; 3] = ["MP4", "MP4 · No sound", "MP3 · Audio only"];
const FORMAT_KEYS: [&str; 3] = ["mp4", "silent", "mp3"];
const DOCS: [&str; 4] = ["txt", "pdf", "docx", "md"];
const COUNTS: [u64; 5] = [10, 25, 50, 100, 200];
const RELEASES: &str = "https://github.com/andreigmn/QuenduDock/releases";
pub struct Engine {
    pub task: fn(Value) -> Result<Value, String>,
    pub cancel: fn(bool),
    pub time: fn(&str) -> Option<u64>,
    pub channel: fn(&str) -> Option<String>,
    pub valid: fn(&str) -> bool,
    pub receive: Receiver<Value>,
    pub send: Sender<Value>,
    pub data: PathBuf,
    pub temp: PathBuf,
    pub destination: PathBuf,
}
struct Art {
    nav: TextureHandle,
    logo: TextureHandle,
    lake: TextureHandle,
    icons: TextureHandle,
    cover: Option<TextureHandle>,
}
fn texture(ctx: &Context, bytes: &[u8]) -> Option<TextureHandle> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limit = image::Limits::default();
    limit.max_image_width = Some(8192);
    limit.max_image_height = Some(8192);
    limit.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limit);
    let im = reader.decode().ok()?.to_rgba8();
    Some(ctx.load_texture(
        "art",
        ColorImage::from_rgba_unmultiplied(
            [im.width() as usize, im.height() as usize],
            im.as_raw(),
        ),
        TextureOptions::LINEAR,
    ))
}
fn clock(t: u64) -> String {
    let mut s = format!("{}:{:02}", t / 60000, t / 1000 % 60);
    if t % 1000 != 0 {
        s += &format!(".{:03}", t % 1000)
    }
    s
}
fn number(scope: usize, custom: &str) -> Option<u64> {
    match scope {
        0..=4 => Some(COUNTS[scope]),
        5 => custom
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|n| *n > 0)
            .map(u64::from),
        6 => Some(0),
        _ => None,
    }
}
fn distinct(text: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    text.lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && seen.insert(*s))
        .map(String::from)
        .collect()
}
fn open(path: &std::ffi::OsStr, reveal: bool) {
    let mut c = Command::new(if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    });
    if reveal && cfg!(target_os = "macos") {
        c.arg("-R");
    }
    if reveal && !cfg!(target_os = "macos") {
        c.arg(Path::new(path).parent().unwrap_or(Path::new("/")));
    } else {
        c.arg(path);
    }
    thread::spawn(move || {
        let _ = c.status();
    });
}
#[derive(Default)]
struct State {
    tab: usize,
    links: [String; 4],
    theme: usize,
    sidebar: bool,
    history_query: String,
    reduced: bool,
    trimming: bool,
    dialog: usize,
    auto: bool,
    checking: bool,
    installed: bool,
    last_check: Option<Instant>,
    update: String,
    missing: String,
    history: Vec<PathBuf>,
    dir: PathBuf,
    status: String,
    progress: f32,
    encode: f32,
    busy: String,
    debounce: Option<Instant>,
    title: String,
    len: u64,
    res: Vec<u64>,
    quality: usize,
    format: usize,
    start: String,
    end: String,
    player: Player,
    doc: usize,
    timed: bool,
    raw: String,
    body: String,
    query: String,
    page: usize,
    copy: bool,
    channel: bool,
    scope: usize,
    custom: String,
    jobs: Vec<(u64, u64)>,
    folder: Option<PathBuf>,
    saved: String,
    source: PathBuf,
    bytes: u64,
    mode: usize,
    mb: String,
    batch: String,
    batch_format: usize,
    note: String,
    smoke: usize,
}
struct App {
    awaiting_agreement: bool,
    capture_agreement: bool,
    agreement_error: bool,
    api: Engine,
    s: State,
    art: Art,
    pending_tools: Option<Value>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Drop for App {
    fn drop(&mut self) {
        self.s.player.pause();
        (self.api.cancel)(true);
        if let Some(t) = self.worker.take() {
            let _ = t.join();
        }
    }
}
impl App {
    fn new(ctx: &Context, api: Engine) -> Self {
        let mut fonts = FontDefinitions::default();
        fonts.font_data.insert("Inter".into(),FontData::from_static(include_bytes!("../assets/Inter-Regular.ttf")).into());
        fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0,"Inter".into());
        ctx.set_fonts(fonts);
        let prefs: Value = fs::read(api.data.join("rust-desktop.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let dir = prefs["destination"]
            .as_str()
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && p.is_dir())
            .unwrap_or_else(|| api.destination.clone());
        let s = State {
            dir,
            sidebar: prefs["history"].as_bool().unwrap_or(false),
            reduced: prefs["reduced_motion"].as_bool().unwrap_or(false),
            theme: prefs["theme"].as_u64().unwrap_or_default().min(2) as usize,
            auto: prefs["automatic_install"].as_bool().unwrap_or(true),
            timed: true,
            custom: "37".into(),
            mb: "19".into(),
            mode: 1,
            start: clock(0),
            end: clock(0),
            ..State::default()
        };
        let art = Art {
            nav:texture(ctx,include_bytes!("../assets/navigation.png")).unwrap(),
            logo: texture(ctx, include_bytes!("../assets/badge128.png")).unwrap(),
            lake: texture(ctx, include_bytes!("../assets/lake.png")).unwrap(),
            icons: texture(ctx, include_bytes!("../assets/icons.png")).unwrap(),
            cover: None,
        };
        let mut a = Self {
            capture_agreement: false,
            awaiting_agreement: !consent::accepted(&api.data),
            agreement_error: false,
            api,
            s,
            art,
            pending_tools: None,
            worker: None,
        };
        a.s.player.volume = 1.;
        if !a.awaiting_agreement {
            a.start();
        }
        a
    }
    fn start(&mut self) {
        self.run("init", json!({}));
        if !cfg!(test) && self.s.auto && std::env::var_os("QD_SMOKE").is_none() {
            self.check()
        }
    }
    fn accept_rules(&mut self) {
        if consent::agree(&self.api.data).is_err() {
            self.agreement_error = true;
            return;
        }
        self.awaiting_agreement = false;
        self.start();
    }
    fn persist(&self) {
        let s = &self.s;
        let _ = fs::create_dir_all(&self.api.data);
        let _ = fs::write(
            self.api.data.join("rust-desktop.json"),
            json!({"reduced_motion":s.reduced,"history":s.sidebar,"theme":s.theme,"automatic_install":s.auto,"destination":s.dir})
                .to_string(),
        );
    }
    fn check(&mut self) {
        if self.s.checking || self.s.installed { return }
        self.s.checking = true;
        self.s.last_check = Some(Instant::now());
        self.s.update = "Checking for signed updates…".into();
        let data = self.api.data.clone();
        let send = self.api.send.clone();
        thread::spawn(move || {
            let msg = updater::check(&data).unwrap_or_else(|e|format!("Update failed. {e}"));
            let _ = send.send(json!({"update":msg,"newer":msg.starts_with("Desktop ")}));
        });
    }
    fn run(&mut self, op: &str, mut request: Value) {
        if !self.s.busy.is_empty() {
            return;
        }
        let s = &mut self.s;
        s.debounce = None;
        s.busy = op.into();
        s.progress = 0.;
        s.encode = 0.;
        if op != "jobs" {
            s.status = match op {
                "inspect" => "Checking video…",
                "preview" => "Preparing preview…",
                "frame" => "Reading full-resolution frame…",
                "channel" => "Listing uploads…",
                "init" => "Starting…",
                _ => "Working…",
            }
            .into()
        }
        request["op"] = json!(op);
        request["dir"] = json!(s.dir);
        request["link"] = json!(s.links[s.tab].trim());
        self.dispatch(request);
    }
    fn dispatch(&mut self, request: Value) {
        (self.api.cancel)(false);
        let task = self.api.task;
        let send = self.api.send.clone();
        self.worker = Some(thread::spawn(move || {
            let mut result = task(request).unwrap_or_else(|e| json!({"error":e}));
            result["done"] = json!(true);
            let _ = send.send(result);
        }));
    }
    fn receive(&mut self, ctx: &Context, e: Value) {
        let s = &mut self.s;
        if let Some(msg) = e["update"].as_str() {
            s.checking = false;
            s.installed = e["newer"] == true;
            s.update = msg.into();
            if e["newer"] == true {
                s.status = msg.into()
            }
        }
        if let Some(list) = e["history"].as_array() {
            s.history = list
                .iter()
                .filter_map(|x| x.as_str().map(PathBuf::from))
                .take(100)
                .collect()
        }
        if let Some(m) = e["missing"].as_array() {
            s.missing = m
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            s.status = if s.missing.is_empty() {
                "Ready".into()
            } else {
                format!("Ready · {} will download on first use.", s.missing)
            }
        }
        if let Some(n) = e["seconds"].as_f64() {
            s.encode = n as f32
        }
        if let Some(p) = e["transcriptProgress"].as_f64() {
            s.progress = p as f32 / 100.
        }
        if let Some(line) = e["saved"].as_str() {
            s.saved.push_str(line);
            s.saved.push('\n');
        }
        if let Some(p) = e["position"].as_str() {
            s.status = p.to_owned()
        }
        if let Some(line) = e["status"].as_str() {
            if let Some(us) = line.strip_prefix("out_time_us=") {
                if s.encode > 0. {
                    s.progress = us.parse::<f32>().unwrap_or_default() / 1e6 / s.encode
                }
                s.status = "Encoding…".into()
            } else {
                if let Some(p) = line
                    .split('%')
                    .next()
                    .and_then(|v| v.split_whitespace().last())
                    .and_then(|v| v.parse::<f32>().ok())
                {
                    s.progress = p / 100.
                }
                s.status = line.into()
            }
        }
        if e["done"] != true {
            return;
        }
        if let Some(request) = e.get("confirmTools") {
            self.pending_tools = Some(request.clone());
            s.status = "Waiting for download approval…".into();
            return;
        }
        let op = std::mem::take(&mut s.busy);
        if let Some(j) = e.get("jobs") {
            s.jobs = serde_json::from_value(j.clone()).unwrap_or_default();
            s.folder = e["folder"].as_str().map(PathBuf::from);
            if let Some(&(n, _)) = s.jobs.first() {
                s.scope = COUNTS.iter().position(|v| *v == n).unwrap_or(5);
                s.custom = n.to_string()
            }
        }
        if let Some(i) = e.get("info") {
            s.title = i["title"].as_str().unwrap_or("Video").into();
            s.len = i["len"].as_u64().unwrap_or(0);
            s.res = serde_json::from_value(i["res"].clone()).unwrap_or_default();
            s.quality = 0;
            s.start = clock(0);
            s.end = clock(s.len);
            s.status = "Ready".into();
            if i["cover"] == true {
                self.art.cover = fs::read(self.api.temp.join("cover"))
                    .ok()
                    .and_then(|b| texture(ctx, &b))
            }
        }
        if let Some(b) = e["body"].as_str() {
            s.raw = e["raw"].as_str().unwrap_or("").into();
            s.body = b.into();
            s.page = 0;
            if s.copy {
                ctx.copy_text(s.body.clone())
            }
        }
        if op == "batch" {
            if let Some(failed) = e["failed"].as_array() {
                let lines = distinct(&s.batch);
                s.batch = failed
                    .iter()
                    .filter_map(|n| lines.get(n.as_u64()?.checked_sub(1)? as usize))
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n");
            } else if e["error"].is_null() {
                s.batch.clear()
            }
        }
        if op == "clearHistory" {
            s.status = "History cleared. Files kept.".into()
        }
        if let Some(msg) = e["message"].as_str() {
            s.status = if s.copy {
                "Copied to clipboard.".into()
            } else {
                msg.to_owned()
            }
        }
        if let Some(err) = e["error"].as_str() {
            s.status = err.into()
        }
        s.copy = false;
        if e["play"] == true {
            s.player.cached = true;
            s.status = "Preview ready".into();
            self.play(false)
        }
        if op == "channel" {
            self.run("jobs", json!({}))
        }
    }
    fn changed(&mut self) {
        let s = &mut self.s;
        s.debounce = None;
        s.status.clear();
        let link = s.links[s.tab].trim().to_owned();
        if s.tab == 0 {
            s.player.reset();
            self.art.cover = None;
            s.len = 0;
            s.title.clear();
            s.res.clear();
            s.start = clock(0);
            s.end = clock(0);
            if link.contains("tiktok.com/@") && link.contains("/photo/") {
                s.links[3] = link;
                s.links[0].clear();
                s.tab = 3;
                return;
            }
            if (self.api.valid)(&link) {
                s.debounce = Some(Instant::now() + Duration::from_millis(450))
            }
        } else if s.tab == 1 {
            s.raw.clear();
            s.body.clear();
            s.query.clear();
            s.jobs.clear();
            s.folder = None;
            s.saved.clear();
            s.channel = (self.api.channel)(&link).is_some();
            if s.channel {
                s.debounce = Some(Instant::now() + Duration::from_millis(400))
            }
        }
    }
    fn range(&self) -> Option<(u64, u64)> {
        let a = (self.api.time)(&self.s.start)?;
        let b = (self.api.time)(&self.s.end)?;
        (a < b && b <= self.s.len).then_some((a, b))
    }
    fn seek(&mut self, pos: u64, until: u64, single: bool) {
        if let Err(e) = self
            .s
            .player
            .start(&self.api.temp.join("preview.mp4"), pos, until, single)
        {
            self.s.status = e
        }
    }
    fn play(&mut self, resume: bool) {
        let Some((a, b)) = self.range() else {
            self.s.status = "Check start and end times.".into();
            return;
        };
        if !self.s.player.cached {
            self.run("preview", json!({}));
            return;
        }
        let p = self.s.player.position;
        self.seek(if resume && p >= a && p < b { p } else { a }, b, false)
    }
    fn transcript(&mut self, ext: &str) {
        self.s.copy = ext == "copy";
        self.run(
            "transcript",
            json!({"ext":ext,"raw":self.s.raw,"timed":self.s.timed}),
        )
    }
    fn pick(&mut self) {
        if let Some(file) = rfd::FileDialog::new()
            .add_filter(
                "Video",
                &[
                    "mp4", "mov", "mkv", "webm", "avi", "m4v", "wmv", "mts", "m2ts",
                ],
            )
            .pick_file()
        {
            self.s.bytes = file.metadata().map(|x| x.len()).unwrap_or_default();
            self.s.source = file;
        }
    }
    fn go(&mut self) {
        if !self.s.busy.is_empty() {
            (self.api.cancel)(true);
            self.s.status = "Cancelling…".into();
            return;
        }
        let s = &self.s;
        match s.tab{
            0 if s.len==0=>self.run("inspect",json!({})),
            0=>{if self.range().is_none(){self.s.status="Check the trim times.".into();return}
                self.run("download",json!({"size":s.res.get(s.quality),"start":s.start,"end":s.end,"format":FORMAT_KEYS[s.format]}))}
            1 if s.channel=>{
                let Some(n)=number(s.scope,&s.custom) else{self.s.status="Enter a positive whole number.".into();return};
                self.s.saved.clear();self.run("channel",json!({"limit":n}))
            }
            1=>self.transcript(DOCS[s.doc]),
            2 if s.source.as_os_str().is_empty()=>self.pick(),
            2=>self.run("compress",json!({"source":s.source,"mode":(["eco","balanced","performance"][s.mode]),"mb":s.mb.parse::<u64>().unwrap_or(0)})),
            _=>self.run("slides",json!({}))
        }
    }
}

pub fn launch(api: Engine) -> eframe::Result {
    // Only the disposable automated launch fixture starts with a pre-agreed profile.
    let smoke = std::env::var_os("QD_SMOKE").is_some() && api.data == api.temp.join("settings");
    let capture = std::env::var("QD_AGREEMENT_THEME").ok().filter(|s| smoke && matches!(s.as_str(), "light" | "dark"));
    if smoke && capture.is_none() {
        consent::agree(&api.data).expect("prepare temporary smoke fixture");
    }
    let logo = eframe::icon_data::from_png_bytes(include_bytes!("../assets/badge256.png")).unwrap();
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_icon(logo)
            .with_inner_size([1150., 745.])
            .with_min_inner_size([750., 675.])
            .with_app_id("com.quenduhub.QuenduDock"),
        ..Default::default()
    };
    eframe::run_native(
        "QuenduDock",
        options,
        Box::new(move |cc| {
            let mut app = App::new(&cc.egui_ctx, api);
            if let Some(theme) = capture {
                assert!(app.awaiting_agreement && app.worker.is_none());
                app.capture_agreement = true;
                app.s.theme = if theme == "dark" { 2 } else { 1 };
            }
            Ok(Box::new(app))
        }),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_entire_channel_is_unlimited() {
        for value in ["", "0", "-1", "1.5", "4294967296"] {
            assert_eq!(number(5, value), None)
        }
        assert_eq!(number(5, "37"), Some(37));
        assert_eq!(number(6, ""), Some(0));
        assert_eq!(number(3, "9"), Some(100));
    }
    #[test]
    fn queue_preserves_order() {
        assert_eq!(
            distinct(" one \r\ntwo\none\n\n three"),
            ["one", "two", "three"]
        );
    }
    pub(super) fn mock(ctx: &Context) -> App {
        let tmp = tempfile::tempdir().unwrap();
        let (send, receive) = std::sync::mpsc::channel();
        let engine = Engine {
            receive,
            send,
            task: |v| Ok(v),
            cancel: |_| (),
            valid: |v| v.contains("youtu.be"),
            time: |s| s.parse::<u64>().ok(),
            channel: |s| s.starts_with('@').then(|| s.to_owned()),
            data: tmp.path().to_owned(),
            temp: PathBuf::new(),
            destination: "Downloads".into(),
        };
        let mut a = App::new(ctx, engine);
        assert!(a.awaiting_agreement && a.worker.is_none() && !a.s.checking);
        a.api.data = tmp.path().join("blocked");
        fs::write(&a.api.data, b"file").unwrap();
        a.accept_rules();
        assert!(a.awaiting_agreement && a.agreement_error && a.worker.is_none());
        a.api.data = tmp.path().to_owned();
        a.accept_rules();
        assert!(!a.awaiting_agreement && consent::accepted(tmp.path()));
        a.worker.take().unwrap().join().unwrap();
        let e = a.api.receive.recv().unwrap();
        a.receive(ctx, e);
        a
    }
    #[test]
    fn desktop_state_transitions() {
        let ctx = Context::default();
        let mut a = mock(&ctx);
        a.s.links[0] = "https://youtu.be/abcdefghijk".into();
        a.changed();
        assert!(a.s.debounce.is_some());
        a.receive(
            &ctx,
            json!({"info":{"title":"Example","len":19005,"res":[1080,480]},"done":true}),
        );
        assert_eq!(a.s.end, "0:19.005");
        assert_eq!(a.s.res[0], 1080);
        a.s.links[0] = "https://www.tiktok.com/@artist/photo/123456789012".into();
        a.changed();
        assert_eq!(a.s.tab, 3);
        assert_eq!(a.s.len, 0);
        a.s.tab = 1;
        a.s.links[1] = "@Example".into();
        a.changed();
        a.receive(
            &ctx,
            json!({"jobs":[[37,24]],"folder":"channel","done":true}),
        );
        assert!(a.s.channel);
        assert_eq!(a.s.scope, 5);
        assert_eq!(a.s.custom, "37");
        a.go();
        // A background update event must not complete the active media job.
        a.receive(&ctx, json!({"update":"Up to date","newer":false}));
        assert_eq!(a.s.busy,"channel");
        let v = a.api.receive.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(v["op"], "channel");
        assert_eq!(v["limit"], 37);
        a.s.busy = "batch".into();
        a.s.batch = "a\nb\na\nc".into();
        a.receive(
            &ctx,
            json!({"done":true,"failed":[2],"error":"Failed line 2"}),
        );
        assert_eq!(a.s.batch, "b");
    }
}

#[cfg(test)]
mod interaction {
    use super::*;
    fn step(ctx: &Context, app: &mut App, pointer: Option<(Pos2, bool)>, w: f32) {
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, 745.))),
            ..Default::default()
        };
        if let Some((pos, pressed)) = pointer {
            input.events.push(eg::Event::PointerMoved(pos));
            input.events.push(eg::Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            });
        }
        let _ = ctx.run(input, |ctx| {
            CentralPanel::default()
                .frame(Frame::NONE)
                .show(ctx, |ui| app.draw(ui, draw::Palette::new(false)));
            app.dialogs(ctx);
        });
    }
    #[test]
    fn click_tabs_history_and_settings() {
        for width in [760., 1150.] {
            let ctx = Context::default();
            let mut app = tests::mock(&ctx);
            app.api.data = std::env::temp_dir().join(format!("qd-ui-test-{}", std::process::id()));
            app.s.sidebar = true;
            let click = |app: &mut App, x, y| {
                step(&ctx, app, None, width);
                for pressed in [true, false] {
                    step(&ctx, app, Some((pos2(x, y), pressed)), width);
                }
            };
            for i in [1,2,3,0] {
                click(&mut app, 28., 129.+47.*i as f32);
                assert_eq!(app.s.tab, i);
            }
            click(&mut app, 28., 654.);
            assert_eq!(app.s.dialog, 4);
            app.s.dialog = 0;
            click(&mut app, 28., 706.);
            assert_eq!(app.s.dialog, 3);
            app.s.dialog = 0;
            click(&mut app, 28., 408.);
            if width > 1012. {
                let _ = fs::remove_file(app.api.data.join("rust-desktop.json"));
                let _ = fs::remove_dir(&app.api.data);
                assert!(!app.s.sidebar)
            } else {
                assert_eq!(app.s.dialog, 2)
            }
        }
    }
}
