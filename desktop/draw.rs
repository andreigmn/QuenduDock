use super::*;
type Color = Color32;
const WHITE: Color = Color::WHITE;
const CLEAR: Color = Color::TRANSPARENT;
#[derive(Clone, Copy)]
pub(super) struct Palette {
    bg: Color,
    panel: Color,
    fg: Color,
    dim: Color,
    line: Color,
    soft: Color,
    accent: Color,
    active: Color,
    blue: Color,
    dark: bool,
}
impl Palette {
    pub(super) fn new(dark: bool) -> Self {
        let [bg, panel, fg, dim, line, soft, accent, active, blue] = (if dark {
            [
                0x101115, 0x1a1c23, 0xf6f7fb, 0xadb1bf, 0x343740, 0x22252e, 0x99b6ff, 0x222e49,
                0x3868ea,
            ]
        } else {
            [
                0xfafbfe, 0xffffff, 0x172038, 0x56617a, 0xd7deec, 0xedf1fa, 0x255ad1, 0xdfe9ff,
                0x3868ea,
            ]
        })
        .map(|n| Color::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8));
        Self {
            bg,
            panel,
            fg,
            dim,
            line,
            soft,
            accent,
            active,
            blue,
            dark,
        }
    }
}
fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn fill(ui: &Ui, a: Rect, rad: u8, color: Color) {
    ui.painter().rect_filled(a, rad, color);
}
fn label(ui: &Ui, a: Rect, name: &str, size: f32, c: Color) {
    let g = ui
        .painter()
        .layout_no_wrap(name.into(), FontId::proportional(size), c);
    let clipped = g.size().x > a.width();
    ui.painter()
        .with_clip_rect(a.intersect(ui.clip_rect()))
        .galley(pos2(a.left(), a.center().y - g.size().y * 0.5), g, c);
    if clipped {
        ui.interact(
            a,
            ui.id().with(("caption", a.left() as i32, a.top() as i32)),
            Sense::hover(),
        )
        .on_hover_text(name);
    }
}
fn btn(ui: &Ui, a: Rect, name: &str, fg: Color, bg: Color, enabled: bool) -> bool {
    let id = ui.id().with(("button", a.left() as i32, a.top() as i32));
    let resp = ui.interact(
        a,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hot = enabled && resp.hovered();
    let t=if ui.style().animation_time<=0. {if hot {1.}else{0.}}else{ui.ctx().animate_bool(id.with("hover"),hot)};
    let mut col = bg;
    if t>0. {
        col = if bg == CLEAR {
            fg.gamma_multiply(0.13*t)
        } else {
            bg.gamma_multiply(1.-0.14*t)
        }
    }
    if resp.has_focus() {
        fill(ui, a.expand(2.), 11, fg)
    }
    fill(ui, a, 9, col);
    ui.painter().text(
        a.center(),
        Align2::CENTER_CENTER,
        name,
        FontId::proportional(if a.height() >= 45. { 16. } else { 14. }),
        if enabled { fg } else { fg.gamma_multiply(0.55) },
    );
    if hot {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand)
    }
    enabled && resp.clicked()
}
fn icon(ui: &Ui, art: &Art, x: f32, y: f32, n: usize, p: Palette) {
    ui.painter().image(
        art.icons.id(),
        r(x, y, 18., 18.),
        r(
            n as f32 / 10.,
            if p.dark { 2. / 3. } else { 1. / 3. },
            0.1,
            1. / 3.,
        ),
        WHITE,
    );
}
fn picture(ui: &Ui, a: Rect, t: &TextureHandle, cover: bool) {
    let ratio = t.aspect_ratio() / a.aspect_ratio();
    let (mut dst, mut uv) = (a, r(0., 0., 1., 1.));
    if cover {
        let size = vec2((1. / ratio).min(1.), ratio.min(1.));
        uv = Rect::from_center_size(pos2(0.5, 0.5), size)
    } else {
        dst = Rect::from_center_size(
            a.center(),
            vec2(a.width() * ratio.min(1.), a.height() * (1. / ratio).min(1.)),
        )
    }
    ui.painter().add(
        eg::epaint::RectShape::filled(dst, if cover { 14 } else { 0 }, WHITE)
            .with_texture(t.id(), uv),
    );
}
fn input(
    ui: &mut Ui,
    a: Rect,
    key: &str,
    v: &mut String,
    hint: &str,
    p: Palette,
    enabled: bool,
) -> Response {
    let id = Id::new(key);
    fill(
        ui,
        a,
        10,
        if ui.memory(|m| m.has_focus(id)) {
            p.blue
        } else {
            p.line
        },
    );
    fill(ui, a.shrink(1.), 9, p.panel);
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(a.shrink2(vec2(10., 0.)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.add_enabled(
        enabled,
        TextEdit::singleline(v)
            .id(id)
            .frame(false)
            .font(FontId::proportional(14.))
            .desired_width(a.width() - 20.)
            .hint_text(hint),
    )
}
fn select(ui: &mut Ui, a: Rect, id: &str, i: &mut usize, labels: &[&str], enabled: bool) -> bool {
    let mut c = ui.new_child(
        UiBuilder::new()
            .max_rect(a)
            .layout(Layout::top_down(Align::Min)),
    );
    if !enabled {
        c.disable()
    }
    c.spacing_mut().interact_size.y = a.height();
    c.spacing_mut().button_padding = vec2(10., 5.);
    let prev = *i;
    ComboBox::from_id_salt(id)
        .selected_text(labels.get(*i).copied().unwrap_or_default())
        .width(a.width())
        .show_ui(&mut c, |ui| {
            for (j, s) in labels.iter().enumerate() {
                ui.selectable_value(i, j, *s);
            }
        });
    *i != prev
}
fn rail(
    ui: &Ui,
    a: Rect,
    id: &str,
    v: &mut f32,
    other: Option<f32>,
    p: Palette,
    enabled: bool,
) -> Option<(bool, f32)> {
    let res = ui.interact(
        a,
        Id::new(id),
        if enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        },
    );
    let left = a.left() + 9.;
    let w = a.width() - 18.;
    let y = a.center().y;
    let lo = other.map_or(0., |_| *v);
    let hi = other.unwrap_or(*v);
    fill(ui, r(left, y - 2., w, 5.), 2, p.line);
    fill(
        ui,
        r(left + lo * w, y - 2., (hi - lo).max(0.) * w, 5.),
        2,
        p.blue,
    );
    for n in [hi, lo]
        .into_iter()
        .take(if other.is_some() { 2 } else { 1 })
    {
        let h = r(left + n * w - 9., y - 12., 18., 25.);
        fill(ui, h, 7, if enabled { p.blue } else { p.dim });
        fill(ui, h.shrink(3.), 4, WHITE);
    }
    if enabled {
        if let Some(point) = res.interact_pointer_pos() {
            let t = ((point.x - left) / w).clamp(0., 1.);
            let key = res.id.with("handle");
            let first = ui.ctx().data_mut(|d| {
                if res.drag_started()
                    || res.clicked()
                    || res.is_pointer_button_down_on() && !res.dragged()
                {
                    d.insert_temp(key, other.is_some() && (lo - t).abs() < (hi - t).abs())
                }
                d.get_temp::<bool>(key).unwrap_or(false)
            });
            if other.is_none() {
                *v = t
            }
            return Some((first, t));
        }
    }
    None
}
impl App {
    fn header(&mut self,ui:&mut Ui,p:Palette,l:f32,right:f32,nav:f32) {
        let idle=self.s.busy.is_empty();
        let h=ui.max_rect().height();
        let dock=ui.max_rect().width()>=1012.;
        fill(ui,r(0.,0.,nav,h),0,if p.dark {Color::from_rgb(22,23,29)} else {Color::from_rgb(240,243,249)});
        fill(ui,r(nav-1.,0.,1.,h),0,p.line);
        picture(ui,r(12.,21.,34.,34.),&self.art.logo,false);
        if nav>60.{
            label(ui,r(52.,18.,126.,40.),"QuenduDock",18.,p.fg);
            label(ui,r(23.,77.,120.,24.),"TOOLS",11.,p.dim);
            label(ui,r(23.,310.,120.,24.),"LIBRARY",11.,p.dim);
        }
        let items=[("Video",109.),("Transcripts",156.),("Compression",203.),("Slides",250.),("Batch downloads",342.),("History",389.),("Discord",h-154.),("Settings",h-60.),("Support this project",h-107.)];
        for (i,(name,y)) in items.into_iter().enumerate(){
            let on=i==self.s.tab || i==5 && self.s.sidebar && dock;
            let col=if on {p.accent} else if i==8 {if p.dark{Color::from_rgb(255,159,190)}else{Color::from_rgb(166,38,96)}} else {p.fg};
            let area=r(8.,y,nav-16.,40.);
            let clicked=btn(ui,area,"",col,if on {p.active}else{CLEAR},idle||i>=5);
            ui.painter().image(self.art.nav.id(),r(20.,y+11.,18.,18.),r(i as f32/10.,if !p.dark{1./3.}else if on{0.}else{2./3.},0.1,1./3.),WHITE);
            if nav>60.{label(ui,r(46.,y,nav-53.,40.),name,if i==8{12.}else{13.},col);}
            else if ui.rect_contains_pointer(area) {ui.interact(area,ui.id().with(("nav_tip",i)),Sense::hover()).on_hover_text(name);}
            if !clicked {continue}
            if i<4 && !on {
                self.s.player.pause();
                self.s.tab = i;
                self.s.status.clear();
                self.s.debounce = None;
                if i == 0 && self.s.len == 0 {
                    self.changed()
                }
                if i == 1 && self.s.channel {
                    self.run("jobs", json!({}))
                }
            }

            match i {
                4=>{self.s.dialog=1;self.s.note.clear();self.s.debounce=None;}
                5 if dock=>{self.s.sidebar=!self.s.sidebar;self.persist()}
                5=>self.s.dialog=2,
                6=>open("https://discord.gg/jqWfQ6aTCs".as_ref(),false),
                7=>self.s.dialog=3,
                8=>self.s.dialog=4,
                _=>{}
            }
        }
        let title=["Download video","Transcripts","Compress video","Save slides"][self.s.tab];
        let sub=["Save a full video or trim it to a shorter clip.","Search captions or export them as a document.","Make a smaller MP4 while keeping your original.","Save TikTok photo posts in their original order."][self.s.tab];
        label(ui,r(l,22.,right-l-125.,40.),title,28.,p.fg);
        label(ui,r(l,64.,right-l,26.),sub,14.,p.dim);
        if select(ui,r(right-110.,24.,110.,38.),"theme",&mut self.s.theme,&["System","Light","Dark"],true){self.persist()}
    }
    fn links(&mut self, ui: &mut Ui, p: Palette, l: f32, right: f32) {
        let tab = self.s.tab;
        let idle = self.s.busy.is_empty();
        label(
            ui,
            r(l, 113., 250., 24.),
            ["Video link", "Video or channel link", "", "Slideshow link"][tab],
            15.,
            p.fg,
        );
        let hint = if tab == 3 {
            "TikTok photos"
        } else {
            "YouTube · Shorts · TikTok"
        };
        ui.painter().text(
            pos2(right, 125.),
            Align2::RIGHT_CENTER,
            hint,
            FontId::proportional(13.),
            p.dim,
        );
        let a = r(l, 144., right - l, 52.);
        fill(ui, a, 10, p.line);
        fill(ui, a.shrink(1.), 9, p.panel);
        icon(ui, &self.art, l + 15., 161., 4, p);
        let field = input(
            ui,
            r(l + 35., 146., a.width() - 168., 48.),
            "link",
            &mut self.s.links[tab],
            [
                "Paste a YouTube or TikTok link",
                "Paste a video link, YouTube channel or @handle",
                "",
                "Paste a TikTok photo post or share link",
            ][tab],
            Palette { line: p.panel, ..p },
            idle,
        );
        let mut changed = field.changed();
        if !self.s.links[tab].is_empty()
            && btn(
                ui,
                r(right - 126., 151., 28., 38.),
                "×",
                p.accent,
                CLEAR,
                idle,
            )
        {
            self.s.links[tab].clear();
            changed = true;
            field.request_focus()
        }
        if btn(
            ui,
            r(right - 94., 151., 87., 38.),
            "     Paste",
            p.accent,
            p.soft,
            idle,
        ) {
            match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                Ok(t) => {
                    self.s.links[tab] = t.trim().into();
                    changed = true
                }
                Err(_) => {
                    self.s.status = "Clipboard unavailable. Paste into the link field.".into()
                }
            }
        }
        icon(ui, &self.art, right - 82., 161., 5, p);
        if idle && !ui.ctx().wants_keyboard_input() && self.s.dialog == 0 {
            if let Some(t) = ui.input(|i| {
                i.events.iter().find_map(|e| {
                    if let eg::Event::Paste(t) = e {
                        Some(t.clone())
                    } else {
                        None
                    }
                })
            }) {
                self.s.links[tab] = t.trim().into();
                changed = true
            }
        }
        if changed {
            self.changed()
        }
        if field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && idle {
            self.go()
        }
    }
    fn transport(&mut self, ui: &mut Ui, p: Palette, a: Rect) {
        fill(ui, a, 0, Color::BLACK);
        if let Some(t) = &self.s.player.texture {
            picture(ui, a, t, false)
        }
        let w = a.width().min(900.);
        let x = a.center().x - w / 2.;
        let y = a.bottom() - 45.;
        fill(ui, r(x, y, w, 45.), 6, Color::from_black_alpha(205));
        let idle = self.s.busy.is_empty();
        let running = self.s.player.running();
        if btn(
            ui,
            r(x + 4., y + 4., 34., 36.),
            if running { "II" } else { "▶" },
            WHITE,
            CLEAR,
            true,
        ) || (ui.input(|i| i.key_pressed(Key::Space)) && !ui.ctx().wants_keyboard_input())
        {
            if running {
                self.s.player.pause()
            } else {
                self.play(true)
            }
        }
        let full = self.s.player.full;
        let len = self.s.len.max(1);
        let mut pos = self.s.player.position as f32 / len as f32;
        let extra = if full { 118. } else { 0. };
        let seek = r(x + 45., y + 3., w - 192. - extra, 38.);
        let seek_id = Id::new("seek");
        let track = ui.interact(seek, seek_id, Sense::click_and_drag());
        let mut selected = None;
        if let Some(cursor) = track.interact_pointer_pos() {
            pos = ((cursor.x - seek.left()) / seek.width()).clamp(0., 1.);
            if track.drag_stopped() || track.clicked() {
                selected = Some(pos)
            }
        }
        if track.drag_stopped() {
            if let Some(cursor) = ui.input(|i| i.pointer.latest_pos()) {
                selected = Some(((cursor.x - seek.left()) / seek.width()).clamp(0., 1.))
            }
        }
        fill(ui, r(seek.left(), y + 20., seek.width(), 4.), 2, p.line);
        fill(
            ui,
            r(seek.left(), y + 20., seek.width() * pos, 4.),
            2,
            p.blue,
        );
        ui.painter()
            .circle_filled(pos2(seek.left() + seek.width() * pos, y + 22.), 6., WHITE);
        if let Some(t) = selected {
            self.seek(
                ((len as f32 * t) as u64).min(len.saturating_sub(50)),
                len,
                !running,
            )
        }
        let mut vol = self.s.player.volume;
        rail(
            ui,
            r(x + w - 139. - extra, y + 5., 91., 34.),
            "volume",
            &mut vol,
            None,
            p,
            true,
        );
        self.s.player.volume = vol;
        if full {
            if btn(
                ui,
                r(x + w - 158., y + 4., 107., 36.),
                "Save frame",
                WHITE,
                p.blue,
                idle,
            ) {
                self.frame()
            }
            fill(
                ui,
                r(x + 8., y - 35., 140., 29.),
                6,
                Color::from_black_alpha(160),
            );
            label(
                ui,
                r(x + 16., y - 35., 125., 29.),
                &clock(self.s.player.position),
                14.,
                WHITE,
            )
        }
        if btn(
            ui,
            r(x + w - 42., y + 4., 38., 36.),
            if full { "Exit" } else { "Full" },
            WHITE,
            CLEAR,
            true,
        ) || full && ui.input(|i| i.key_pressed(Key::Escape))
        {
            self.s.player.full = !full;
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::Fullscreen(!full))
        }
    }
    fn frame(&mut self) {
        self.s.player.pause();
        self.run(
            "frame",
            json!({"ms":self.s.player.position.min(self.s.len.saturating_sub(1))}),
        )
    }
    fn video(&mut self, ui: &mut Ui, p: Palette, a: Rect, x: f32, b: f32) {
        let y = a.top();
        let half = (b - 10.) / 2.;
        let idle = self.s.busy.is_empty();
        let enabled = idle && self.s.len > 0;
        if self.s.player.cached {
            self.transport(ui, p, a)
        } else {
            picture(
                ui,
                a,
                self.art.cover.as_ref().unwrap_or(&self.art.lake),
                true,
            );
            if self.s.len > 0
                && btn(
                    ui,
                    Rect::from_center_size(a.center(), vec2(144., 40.)),
                    "▶  Play preview",
                    p.accent,
                    p.panel,
                    idle,
                )
            {
                self.play(false)
            }
        }
        let w = a.width() - if self.s.player.cached { 118. } else { 0. };
        label(
            ui,
            r(a.left(), a.bottom() + 8., w, 26.),
            if self.s.len > 0 {
                &self.s.title
            } else {
                "Your preview will appear here"
            },
            16.,
            p.fg,
        );
        let note = if self.s.player.cached {
            format!(
                "{}  ·  {}p PNG",
                clock(self.s.player.position),
                self.s.res[0]
            )
        } else if self.s.len > 0 {
            format!("{}  ·  Preview uses a temporary copy.", clock(self.s.len))
        } else {
            "Paste a link to see the video and available qualities.".into()
        };
        label(ui, r(a.left(), a.bottom() + 35., w, 22.), &note, 13., p.dim);
        if self.s.player.cached
            && btn(
                ui,
                r(a.right() - 110., a.bottom() + 16., 110., 37.),
                "Save frame",
                p.accent,
                p.soft,
                idle,
            )
        {
            self.frame()
        }
        if !self.s.trimming {
            label(ui,r(x,y,b,24.),"Video quality",14.,p.fg);
            let mut labels:Vec<_>=self.s.res.iter().map(|n|format!("{n}p")).collect();
            if labels.is_empty(){labels.push("Best available".to_owned());}
            select(ui,r(x,y+30.,b,44.),"quality",&mut self.s.quality,&labels.iter().map(String::as_str).collect::<Vec<_>>(),enabled&&self.s.format!=2);
            label(ui,r(x,y+94.,b,24.),"File format",14.,p.fg);
            select(ui,r(x,y+124.,b,44.),"format",&mut self.s.format,&FORMATS,idle);
            if btn(ui,r(x,y+190.,b,40.),"Trim video",p.accent,p.soft,idle){self.s.trimming=true}
            return;
        }
        if btn(ui,r(x,y+282.,b,32.),"Turn off trim",p.accent,p.soft,idle){
            self.s.start=clock(0);self.s.end=clock(self.s.len);self.s.trimming=false;
        }
        for (i, name) in ["Quality", "Export", "Start", "End"]
            .into_iter()
            .enumerate()
        {
            label(
                ui,
                r(
                    x + (i % 2) as f32 * (half + 10.),
                    y + (i / 2) as f32 * 87.,
                    half,
                    21.,
                ),
                name,
                15.,
                if enabled { p.fg } else { p.dim },
            )
        }
        let mut qualities: Vec<String> = self
            .s
            .res
            .iter()
            .enumerate()
            .map(|(i, n)| {
                if i == 0 {
                    format!("{n}p · Best")
                } else {
                    format!("{n}p")
                }
            })
            .collect();
        if qualities.is_empty() {
            qualities.push("Best available".into())
        }
        select(
            ui,
            r(x, y + 26., half, 44.),
            "quality",
            &mut self.s.quality,
            &qualities.iter().map(String::as_str).collect::<Vec<_>>(),
            enabled && self.s.format != 2,
        );
        select(
            ui,
            r(x + half + 10., y + 26., half, 44.),
            "format",
            &mut self.s.format,
            &FORMATS,
            idle,
        );
        input(
            ui,
            r(x, y + 113., half, 44.),
            "start",
            &mut self.s.start,
            "0:00",
            p,
            enabled,
        );
        input(
            ui,
            r(x + half + 10., y + 113., half, 44.),
            "end",
            &mut self.s.end,
            "0:00",
            p,
            enabled,
        );
        let len = self.s.len.max(1);
        let (lo, hi) = self.range().unwrap_or((0, len));
        let mut v = lo as f32 / len as f32;
        if let Some((first, t)) = rail(
            ui,
            r(x, y + 167., b, 33.),
            "trim",
            &mut v,
            Some(hi as f32 / len as f32),
            p,
            enabled,
        ) {
            let n = (t * len as f32).round() as u64;
            if first {
                self.s.start = clock(n.min(hi - 1))
            } else {
                self.s.end = clock(n.max(lo + 1).min(len))
            }
        }
        if btn(
            ui,
            r(x, y + 207., 101., 36.),
            "Reset trim",
            p.accent,
            CLEAR,
            enabled,
        ) {
            self.s.start = clock(0);
            self.s.end = clock(len)
        }
        if btn(
            ui,
            r(x + b - 148., y + 207., 148., 36.),
            "▶  Play selection",
            p.accent,
            p.soft,
            enabled,
        ) {
            self.play(false)
        }
        label(
            ui,
            r(x, y + 253., b, 24.),
            if self.s.len > 0 && self.range().is_none() {
                "Check the start and end times."
            } else if lo != 0 || hi != len {
                "Trimming downloads the full video first."
            } else {
                "Drag the handles or enter times to trim a clip."
            },
            13.,
            p.dim,
        );
    }
}
impl App {
    fn docs(&mut self, ui: &mut Ui, p: Palette, a: Rect, x: f32, b: f32) {
        let idle = self.s.busy.is_empty();
        let (l, y, w) = (a.left(), a.top(), a.width());
        fill(ui, a, 16, p.soft);
        if self.s.channel {
            icon(ui, &self.art, l + 18., y + 22., 7, p);
            label(
                ui,
                r(l + 45., y + 14., w - 60., 32.),
                &self.s.links[1],
                15.,
                p.fg,
            );
            let mut area = ui.new_child(UiBuilder::new().max_rect(r(
                l + 18.,
                y + 58.,
                w - 36.,
                a.height() - 78.,
            )));
            ScrollArea::vertical()
                .stick_to_bottom(true)
                .show(&mut area, |ui| {
                    if self.s.saved.is_empty() {
                        ui.label("Saved transcripts will appear here as they finish.");
                    } else {
                        ui.label(&self.s.saved);
                    }
                });
            label(ui, r(x, y, b, 30.), "Channel uploads", 17., p.fg);
            select(
                ui,
                r(x, y + 40., b, 43.),
                "scope",
                &mut self.s.scope,
                &[
                    "Latest 10",
                    "Latest 25",
                    "Latest 50",
                    "Latest 100",
                    "Latest 200",
                    "Custom",
                    "Entire channel",
                ],
                idle,
            );
            if self.s.scope == 5 {
                input(
                    ui,
                    r(x, y + 93., b, 42.),
                    "custom",
                    &mut self.s.custom,
                    "New TXT files",
                    p,
                    idle,
                );
            }
            let count = number(self.s.scope, &self.s.custom);
            let msg = match self.s.jobs.iter().find(|j| Some(j.0) == count) {
                Some((goal, saved)) => {
                    format!("{saved} of {goal} saved · {} remaining", goal - saved)
                }
                None if count.is_none() => "Enter a positive whole number.".into(),
                None => "Existing files and missing captions are skipped.".into(),
            };
            label(ui, r(x, y + 147., b, 26.), &msg, 13., p.accent);
            label(
                ui,
                r(x, y + 181., b, 26.),
                "Save one TXT file per captioned video.",
                14.,
                p.fg,
            );
            label(
                ui,
                r(x, y + 211., b, 24.),
                "Return to the same folder to resume.",
                13.,
                p.dim,
            );
            return;
        }
        if self.s.body.is_empty() {
            icon(ui, &self.art, l + 22., y + 23., 2, p);
            label(
                ui,
                r(l + 50., y + 16., w - 64., 32.),
                "Transcript preview",
                17.,
                p.fg,
            );
            for (i, line) in [
                "Paste a YouTube video, Short or TikTok video.",
                "Preview, copy or save the available captions.",
                "Paste a channel link or @handle to choose",
                "recent uploads or the entire channel.",
            ]
            .iter()
            .enumerate()
            {
                label(
                    ui,
                    r(l + 21., y + 60. + i as f32 * 25., w - 40., 24.),
                    line,
                    13.,
                    p.dim,
                )
            }
            if btn(
                ui,
                r(l + 21., y + 183., w - 42., 42.),
                "Preview transcript",
                p.accent,
                p.panel,
                idle,
            ) {
                self.transcript("preview")
            }
        } else {
            if input(
                ui,
                r(l + 15., y + 14., w - 30., 39.),
                "search",
                &mut self.s.query,
                "Search transcript",
                p,
                true,
            )
            .changed()
            {
                self.s.page = 0
            }
            let q = self.s.query.to_lowercase();
            let lines = self
                .s
                .body
                .lines()
                .filter(|v| q.is_empty() || v.to_lowercase().contains(&q))
                .collect::<Vec<_>>();
            let count = ((a.height() - 117.) / 24.) as usize;
            let mut area = ui.new_child(UiBuilder::new().max_rect(r(
                l + 17.,
                y + 60.,
                w - 34.,
                a.height() - 112.,
            )));
            ScrollArea::vertical()
                .id_salt(("text", self.s.page))
                .show(&mut area, |ui| {
                    for line in lines.iter().skip(self.s.page).take(count) {
                        ui.label(*line);
                    }
                });
            let bottom = a.bottom() - 43.;
            label(
                ui,
                r(l + 18., bottom, w - 184., 32.),
                &format!("{} lines", lines.len()),
                13.,
                p.dim,
            );
            if btn(
                ui,
                r(a.right() - 166., bottom, 70., 32.),
                "Back",
                p.accent,
                p.panel,
                self.s.page > 0,
            ) {
                self.s.page = self.s.page.saturating_sub(count)
            }
            if btn(
                ui,
                r(a.right() - 88., bottom, 70., 32.),
                "Next",
                p.accent,
                p.panel,
                self.s.page + count < lines.len(),
            ) {
                self.s.page += count
            }
        }
        label(ui, r(x, y, b, 30.), "Export format", 17., p.fg);
        let half = (b - 10.) / 2.;
        for (i, name) in ["Text", "PDF", "Word (.docx)", "Markdown"]
            .into_iter()
            .enumerate()
        {
            let on = self.s.doc == i;
            if btn(
                ui,
                r(
                    x + (i % 2) as f32 * (half + 10.),
                    y + 41. + (i / 2) as f32 * 49.,
                    half,
                    41.,
                ),
                name,
                if on { WHITE } else { p.fg },
                if on { p.blue } else { p.soft },
                idle,
            ) {
                self.s.doc = i
            }
        }
        if btn(
            ui,
            r(x, y + 148., b, 38.),
            if self.s.timed {
                "Timestamps on"
            } else {
                "Timestamps off"
            },
            p.accent,
            if self.s.timed { p.active } else { p.panel },
            idle,
        ) {
            self.s.timed = !self.s.timed;
            if !self.s.raw.is_empty() {
                self.transcript("preview")
            }
        }
        if btn(
            ui,
            r(x, y + 200., b, 44.),
            "Copy to clipboard",
            p.accent,
            p.soft,
            idle,
        ) {
            self.transcript("copy")
        }
    }
    fn compress(&mut self, ui: &mut Ui, p: Palette, a: Rect, x: f32, b: f32) {
        let idle = self.s.busy.is_empty();
        let selected = !self.s.source.as_os_str().is_empty();
        let mid = a.center();
        if btn(ui, a, "", p.accent, p.soft, idle) {
            self.pick()
        }
        icon(ui, &self.art, mid.x - 9., mid.y - 60., 0, p);
        let name = self
            .s
            .source
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(r(a.left() + 14., mid.y - 25., a.width() - 28., 96.))
                .layout(Layout::top_down(Align::Center)),
        );
        child.add(
            Label::new(
                RichText::new(if selected {
                    name.as_ref()
                } else {
                    "Choose a video"
                })
                .size(17.)
                .color(p.fg),
            )
            .truncate(),
        );
        if selected {
            child.label(format!("{:.2} MB", self.s.bytes as f64 / 1e6));
            child.colored_label(p.accent, "Change video");
        } else {
            child.label("MP4 · MOV · MKV · WebM · AVI");
        }
        label(ui, r(x, 148., b - 124., 39.), "Maximum size", 17., p.fg);
        input(
            ui,
            r(x + b - 124., 145., 86., 42.),
            "mb",
            &mut self.s.mb,
            "19",
            p,
            idle,
        );
        label(ui, r(x + b - 28., 147., 28., 40.), "MB", 14., p.dim);
        let m = self.s.mb.parse::<u64>().unwrap_or_default();
        let mut v = (m.clamp(1, 2000) - 1) as f32 / 1999.;
        if rail(ui, r(x, 207., b, 39.), "size", &mut v, None, p, idle).is_some() {
            self.s.mb = ((v * 1999.).round() as u64 + 1).to_string()
        }
        label(ui, r(x, 250., 70., 20.), "1 MB", 13., p.dim);
        label(ui, r(x + b - 64., 250., 64., 20.), "2,000 MB", 13., p.dim);
        for (i, n) in [9, 19, 24, 49, 99].into_iter().enumerate() {
            let bw = (b + 5.) / 5.;
            if btn(
                ui,
                r(x + i as f32 * bw, 286., bw - 5., 34.),
                &format!("{n} MB"),
                if n == m { WHITE } else { p.accent },
                if n == m { p.blue } else { p.soft },
                idle,
            ) {
                self.s.mb = n.to_string()
            }
        }
        fill(ui, r(x, 343., b, 43.), 12, p.soft);
        for (i, name) in ["Eco", "Balanced", "Performance"].into_iter().enumerate() {
            let on = i == self.s.mode;
            let bw = (b - 8.) / 3.;
            if btn(
                ui,
                r(x + 4. + i as f32 * bw, 347., bw, 35.),
                name,
                if on { WHITE } else { p.fg },
                if on { p.blue } else { CLEAR },
                idle,
            ) {
                self.s.mode = i
            }
        }
        label(
            ui,
            r(x, 393., b, 24.),
            [
                "Lower CPU use for slower PCs.",
                "Moderate CPU use for everyday compression.",
                "Faster compression with higher CPU use.",
            ][self.s.mode],
            13.,
            p.dim,
        );
        let msg = if !(1..=2000).contains(&m) {
            "Enter a whole number from 1 to 2,000 MB.".into()
        } else if !selected {
            "Smaller files may lose detail.".into()
        } else if self.s.bytes <= m * 1_000_000 {
            "Already within the limit. Original kept.".into()
        } else {
            format!(
                "At least {:.0}% smaller. Detail may be reduced.",
                (100. - m as f64 * 1e8 / self.s.bytes as f64).ceil()
            )
        };
        label(ui, r(x, 443., b, 24.), &msg, 13., p.dim);
        label(
            ui,
            r(x, 474., b, 24.),
            "MP4 · Processed locally · Original kept",
            13.,
            p.dim,
        );
    }
    fn footer(&mut self, ui: &mut Ui, p: Palette, l: f32, right: f32, y: f32) {
        let idle = self.s.busy.is_empty();
        let w = right - l;
        fill(ui, r(l, y, w, 1.), 0, p.line);
        label(ui, r(l, y + 16., 120., 22.), "Save to", 15., p.fg);
        icon(ui, &self.art, l, y + 44., 7, p);
        let name = self.s.dir.to_string_lossy();
        let dw = (name.chars().count() as f32 * 8. + 10.).min(w - 390.);
        label(ui, r(l + 25., y + 38., dw, 30.), &name, 13., p.fg);
        if btn(
            ui,
            r(l + dw + 28., y + 38., 68., 31.),
            "Change",
            p.accent,
            CLEAR,
            idle,
        ) {
            let mut picker = rfd::FileDialog::new().set_title("Choose a destination");
            if self.s.dir.is_dir() {
                picker = picker.set_directory(&self.s.dir)
            }
            if let Some(dir) = picker.pick_folder() {
                self.s.dir = dir;
                self.s.folder = None;
                self.persist();
                if self.s.tab == 1 && self.s.channel {
                    self.run("jobs", json!({}))
                }
            }
        }
        if btn(
            ui,
            r(l + dw + 100., y + 38., 30., 31.),
            "",
            p.accent,
            CLEAR,
            true,
        ) {
            let path = if self.s.tab == 1 && self.s.channel {
                self.s
                    .folder
                    .as_ref()
                    .filter(|p| p.exists())
                    .unwrap_or(&self.s.dir)
            } else {
                &self.s.dir
            };
            if fs::create_dir_all(path).is_ok() {
                open(path.as_os_str(), false)
            } else {
                self.s.status = "Could not open folder.".into()
            }
        }
        icon(ui, &self.art, l + dw + 106., y + 44., 8, p);
        let s = &self.s;
        let goal = number(s.scope, &s.custom);
        let title = if !idle {
            "Cancel".to_string()
        } else {
            match s.tab {
                0 if s.len == 0 => "Check link".into(),
                0 => ["Download MP4", "Save silent MP4", "Save MP3"][s.format].into(),
                1 if s.channel => s
                    .jobs
                    .iter()
                    .find(|v| Some(v.0) == goal)
                    .map(|(g, n)| format!("Resume · {} left", g - n))
                    .unwrap_or_else(|| "Download transcripts".into()),
                1 => [
                    "Download TXT",
                    "Download PDF",
                    "Download Word",
                    "Download Markdown",
                ][s.doc]
                    .into(),
                2 if s.source.as_os_str().is_empty() => "Choose video".into(),
                2 => "Compress MP4".into(),
                _ => "Download ZIP".into(),
            }
        };
        let m = s.mb.parse::<u64>().unwrap_or_default();
        let disabled = idle
            && s.tab == 2
            && !s.source.as_os_str().is_empty()
            && (!(1..=2000).contains(&m) || s.bytes <= m * 1000000);
        if btn(
            ui,
            r(right - 224., y + 19., 224., 49.),
            &title,
            WHITE,
            if !idle {
                Color::from_rgb(170, 62, 54)
            } else if disabled {
                p.dim
            } else {
                p.blue
            },
            !disabled,
        ) {
            self.go()
        }
        if !idle {
            fill(ui, r(l, y + 77., w, 5.), 2, p.line);
            fill(
                ui,
                r(l, y + 77., w * self.s.progress.clamp(0., 1.), 5.),
                2,
                p.blue,
            )
        }
        label(ui, r(l, y + 86., w, 24.), &self.s.status, 13., p.dim)
    }
    fn history(&mut self, ui: &mut Ui) {
        ui.add(TextEdit::singleline(&mut self.s.history_query).hint_text("Search downloads"));
        let query=self.s.history_query.to_lowercase();
        if ui.button("Clear history").clicked() {
            self.run("clearHistory", json!({}))
        }
        ui.small("Clearing history keeps your files.");
        ui.separator();
        if self.s.history.is_empty() {
            ui.label("No saved files yet.");
        }
        ScrollArea::vertical()
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for path in &self.s.history {
                    let file = path.file_name().unwrap_or_default().to_string_lossy();
                    if !file.to_lowercase().contains(&query){continue;}
                    let title = if file.chars().count() > 62 {
                        let end = file.chars().count() - 30;
                        format!(
                            "{}…{}",
                            file.chars().take(30).collect::<String>(),
                            file.chars().skip(end).collect::<String>()
                        )
                    } else {
                        file.into_owned()
                    };
                    if ui.link(title).on_hover_text(path.display().to_string()).clicked() {
                        if path.is_file() {
                            open(path.as_os_str(), true)
                        } else {
                            self.s.status = "File is no longer available.".into()
                        }
                    }
                    ui.separator();
                }
            });
    }
    pub(super) fn dialogs(&mut self, ctx: &Context) {
        let dialog = self.s.dialog;
        if dialog == 0 {
            return;
        }
        let mut visible = true;
        Window::new(["","Batch","History","Settings","Support this project"][dialog]).open(&mut visible).anchor(Align2::CENTER_CENTER,Vec2::ZERO).resizable(false).collapsible(false).default_width(456.).max_height(510.).show(ctx,|ui|{
        ui.set_width(456.);
        match dialog{
        1=>{
            ui.label("Paste up to 100 links, one per line");
            ScrollArea::vertical().max_height(232.).show(ui,|ui|{ui.add(TextEdit::multiline(&mut self.s.batch).desired_rows(9).desired_width(f32::INFINITY));});
            ui.horizontal(|ui|{
                ComboBox::from_id_salt("batch-format").selected_text(FORMATS[self.s.batch_format]).show_ui(ui,|ui|{
                    for(i,t)in FORMATS.into_iter().enumerate(){ui.selectable_value(&mut self.s.batch_format,i,t);}
                });
                ui.small(format!("{} / 100 unique links",distinct(&self.s.batch).len()));
                if ui.button("Start batch").clicked(){
                    let links=distinct(&self.s.batch);
                    if (1..=100).contains(&links.len()){
                        self.s.dialog=0;
                        self.run("batch",json!({"links":links,"format":FORMAT_KEYS[self.s.batch_format]}))
                    }else{self.s.note="Enter 1–100 different links.".into()}
                }
            });
            ui.label(&self.s.note);
        }
        2=>self.history(ui),
        4=>{
            ui.label("Help keep QuenduDock free and open source.");
            if ui.link("Support on Ko-fi ↗").clicked(){open("https://ko-fi.com/quendu".as_ref(),false)}
            if ui.link("Star on GitHub ↗").clicked(){open("https://github.com/andreigmn/QuenduDock".as_ref(),false)}
            if ui.link("Join Discord ↗").clicked(){open("https://discord.gg/jqWfQ6aTCs".as_ref(),false)}
        }
        _=>{
            ui.heading(format!("QuenduDock · {}",VERSION));
            if ui.checkbox(&mut self.s.reduced,"Reduce motion").changed(){self.persist()}
            if !self.s.missing.is_empty(){
                ui.label(format!("Download on first use · {}",self.s.missing));
                ui.label("QuenduDock asks before downloading and verifying media tools.");
            }
            ui.separator();
            if ui.checkbox(&mut self.s.auto,"Automatically install signed updates").changed(){self.persist(); if self.s.auto {self.check()}}
            ui.horizontal(|ui|{
                if ui.add_enabled(!self.s.checking && !self.s.installed, Button::new("Check and install now")).clicked(){self.check()}
                if ui.link("Download releases ↗").clicked(){open(RELEASES.as_ref(),false)}
            });
            ui.label(&self.s.update);
            ui.label("Updates take effect next time you open QuenduDock.");
            ui.separator();ui.label("Playing a preview downloads a temporary copy. Trimming downloads the full video before saving your clip.");
            ui.label("Use only media you have permission to save.");
            if ui.link("Join our Discord ↗").clicked(){open("https://discord.gg/jqWfQ6aTCs".as_ref(),false)}
        }}
    });
        if !visible || ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.s.dialog = 0
        }
    }
    pub(super) fn draw(&mut self, ui: &mut Ui, p: Palette) {
        let screen = ui.max_rect();
        if self.s.player.full {
            self.transport(ui, p, screen);
            if !self.s.status.is_empty() {
                fill(
                    ui,
                    r(8., 8., screen.width() - 16., 33.),
                    8,
                    Color::from_black_alpha(170),
                );
                label(
                    ui,
                    r(17., 8., screen.width() - 36., 33.),
                    &self.s.status,
                    14.,
                    WHITE,
                )
            }
            return;
        }
        let side = screen.width() >= 1012. && self.s.sidebar;
        let w = screen.width() - if side { 272. } else { 0. };
        let h = screen.height();
        let nav=if w>=850. {182.}else{58.};
        let gutter=((w-nav-1030.)/2.).max(22.);
        let l=nav+gutter;
        let right=w-gutter;
        let left=(right-l-22.)*0.53;
        let x=l+left+22.;
        let b = right - x;
        if self.s.dialog != 0 {
            ui.disable()
        }
        self.header(ui, p, l, right, nav);
        let footer = if self.s.tab == 2 { 540. } else { 564. } + (h - 688.).clamp(0., 200.) / 2.;
        if self.s.tab != 2 {
            self.links(ui, p, l, right)
        }
        let shift = if self.s.reduced {0.} else {
            let t=ui.ctx().animate_bool_with_time(Id::new("qd-sidebar"),side,0.22);
            if side {(1.-t)*24.}else{0.}
        };
        let a = r(l, 224., left, footer - 317.);
        match self.s.tab {
            0 => self.video(ui, p, a, x, b),
            1 => self.docs(ui, p, r(l, 224., left, footer - 248.), x, b),
            2 => self.compress(ui, p, r(l, 147., left, footer - 177.), x, b),
            _ => {
                picture(ui, a, &self.art.lake, true);
                label(
                    ui,
                    r(l, a.bottom() + 10., left, 26.),
                    "TikTok slideshows",
                    17.,
                    p.fg,
                );
                label(
                    ui,
                    r(x, 251., b, 30.),
                    "Download photos in order",
                    17.,
                    p.fg,
                );
                for (i, (k, v)) in [
                    ("Format", "ZIP"),
                    ("Filenames", "001, 002, 003 …"),
                    ("Images", "Original file types"),
                ]
                .into_iter()
                .enumerate()
                {
                    let y = 299. + 44. * i as f32;
                    label(ui, r(x, y, 105., 37.), k, 14., p.dim);
                    label(ui, r(x + 110., y, b - 110., 37.), v, 14., p.fg);
                    fill(ui, r(x, y + 39., b, 1.), 0, p.line)
                }
                label(
                    ui,
                    r(x, 451., b, 23.),
                    "If a share link fails, paste the full photo URL.",
                    13.,
                    p.dim,
                );
            }
        }
        self.footer(ui, p, l, right, footer);
        if side {
            let w=w+shift;
            fill(ui, r(w, 0., 272., h), 0, p.panel);
            fill(ui, r(w, 0., 1., h), 0, p.line);
            label(ui, r(w + 18., 15., 190., 35.), "Download history", 18., p.fg);
            if btn(ui, r(w + 216., 15., 39., 35.), "×", p.accent, CLEAR, true) {
                self.s.sidebar = false;
                self.persist()
            }
            let mut sidebar =
                ui.new_child(UiBuilder::new().max_rect(r(w + 18., 60., 236., h - 77.)));
            self.history(&mut sidebar)
        }
    }
}
impl App {
    fn agreement(&mut self, ctx: &Context) {
        let mut agree = false;
        let mut exit = false;
        let dark = self.s.theme == 2 || self.s.theme == 0 && ctx.system_theme() == Some(Theme::Dark);
        let c = consent::colors(dark);
        let color = |n: u32| Color::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8);
        let p = Palette::new(dark);
        CentralPanel::default().frame(Frame::NONE.fill(p.bg)).show(ctx, |_| {});
        eg::Area::new(Id::new("responsible-use"))
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .movable(false)
            .show(ctx, |ui| {
                Frame::NONE.fill(color(c.panel)).stroke(Stroke::new(1_f32, p.line))
                    .corner_radius(20).inner_margin(36).show(ui, |ui| {
                    ui.set_width(520.);
                    ui.vertical_centered(|ui| {
                        ui.image((self.art.logo.id(), vec2(64., 64.)));
                        ui.add_space(10.);
                        ui.heading(RichText::new(consent::TITLE).size(27.).strong().color(color(c.text)));
                    });
                    ui.add_space(20.);
                    ui.label(RichText::new(consent::RULES).size(17.).color(color(c.text)));
                    ui.add_space(16.);
                    ui.label(RichText::new(consent::NOTICE).size(15.).color(color(c.note)));
                    if self.agreement_error {
                        ui.colored_label(if dark { Color::from_rgb(255,175,175) } else { Color::from_rgb(162,24,36) }, consent::ERROR);
                    }
                    ui.add_space(24.);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.;
                        let button = |label, fg, bg| Button::new(RichText::new(label).size(16.).strong().color(color(fg)))
                            .fill(color(bg)).stroke(Stroke::NONE).corner_radius(10);
                        exit = ui.add_sized([220., 46.], button(consent::EXIT, c.text, c.secondary)).clicked();
                        agree = ui.add_sized([288., 46.], button(consent::ACCEPT, 0xffffff, consent::PRIMARY)).clicked();
                    });
                });
            });
        if exit || ctx.input(|i| i.key_pressed(Key::Escape)) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else if agree {
            self.accept_rules();
            ctx.request_repaint();
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if self.awaiting_agreement {
            self.agreement(ctx);
            if self.capture_agreement { self.smoke(ctx); }
            return;
        }
        if self.s.auto && self.s.last_check.is_some_and(|t|t.elapsed() >= Duration::from_secs(21600)) {
            self.check();
        }
        while let Ok(e) = self.api.receive.try_recv() {
            self.receive(ctx, e)
        }
        if let Err(e) = self.s.player.tick(ctx) {
            self.s.status = e
        }
        if self.s.dialog == 0 && self.s.debounce.is_some_and(|t| t <= Instant::now()) {
            self.s.debounce = None;
            if self.s.tab == 0 {
                self.run("inspect", json!({}))
            } else if self.s.tab == 1 {
                self.run("jobs", json!({}))
            }
        }
        ctx.request_repaint_after(Duration::from_millis(
            if self.s.busy.is_empty() && self.s.debounce.is_none() {
                600
            } else {
                70
            },
        ));
        let dark =
            self.s.theme == 2 || self.s.theme == 0 && ctx.system_theme() == Some(Theme::Dark);
        let p = Palette::new(dark);
        let mut v = if dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        v.panel_fill = p.bg;
        v.window_fill = p.panel;
        v.override_text_color = Some(p.fg);
        v.widgets.inactive.weak_bg_fill = p.panel;
        v.widgets.inactive.bg_stroke = Stroke::new(1_f32, p.line);
        v.widgets.inactive.corner_radius = 9.into();
        ctx.set_visuals(v);
        ctx.style_mut(|s|s.animation_time=if self.s.reduced {0.0}else{0.18});
        CentralPanel::default()
            .frame(Frame::NONE.fill(p.bg))
            .show(ctx, |ui| self.draw(ui, p));
        self.dialogs(ctx);
        if let Some(request) = &self.pending_tools {
            let names = request["approved"].as_array().unwrap().iter()
                .filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
            let mut answer = None;
            eg::Modal::new(Id::new("download-tools")).show(ctx, |ui| {
                ui.set_max_width(360.);
                ui.heading("Download media tools?");
                ui.label(format!("This task needs {names}. QuenduDock will download them from GitHub, verify them and run them from your user folder."));
                ui.horizontal(|ui| {
                    if ui.button("Download and continue").clicked() { answer = Some(true); }
                    if ui.button("Cancel").clicked() { answer = Some(false); }
                });
            });
            if let Some(approved) = answer {
                let request = self.pending_tools.take().unwrap();
                if approved {
                    self.dispatch(request);
                } else {
                    self.s.busy.clear();
                    self.s.status = "Tool download cancelled.".into();
                }
            }
        }
        if std::env::var_os("QD_SMOKE").is_some() {
            self.smoke(ctx)
        }
    }
}
impl App {
    fn smoke(&mut self, ctx: &Context) {
        ctx.request_repaint();
        if !self.s.busy.is_empty() {
            return;
        }
        self.s.smoke += 1;
        match self.s.smoke {
            1..=5 if self.capture_agreement => (),
            1 => {
                println!("Rust desktop ready · {}", self.s.status);
                self.s.tab = 1
            }
            2 => {
                self.s.links[1] = "@Example".into();
                self.s.channel = true;
                self.s.scope = 5;
                self.s.dialog = 1
            }
            3 => {
                self.s.dialog = 2;
                self.s.tab = 2
            }
            4 => {
                self.s.dialog = 3;
                self.s.tab = 3;
                self.s.theme = 2
            }
            5 => {
                self.s.dialog = 0;
                self.s.tab = 0;
                self.s.theme = 1
            }
            7 => ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default())),
            9.. => {
                if std::env::var_os("QD_CAPTURE").is_none() || self.s.smoke > 30 {
                    ctx.send_viewport_cmd(ViewportCommand::Close)
                }
            }
            _ => (),
        }
        if let Some(dest) = std::env::var_os("QD_CAPTURE") {
            let events = ctx.input(|i| i.events.clone());
            {
                for e in &events {
                    if let eg::Event::Screenshot { image, .. } = e {
                        let pixels = image
                            .pixels
                            .iter()
                            .flat_map(|p| p.to_array())
                            .collect::<Vec<_>>();
                        let _ = image::save_buffer(
                            &dest,
                            &pixels,
                            image.width() as u32,
                            image.height() as u32,
                            image::ColorType::Rgba8,
                        );
                        ctx.send_viewport_cmd(ViewportCommand::Close)
                    }
                }
            }
        }
    }
}
