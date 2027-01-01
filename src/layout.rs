impl Ui {
    unsafe fn draw(&mut self, c: &mut Canvas) {
        let dockable = self.width >= 1012 && !self.full;
        let sidebar = dockable && !self.collapsed;
        let (w,h) = (self.width - if sidebar {272} else {0}, self.height);
        let (bg, panel, fg, dim, line, soft, accent, active, blue, disabled) = if c.dark {
            (
                0x0e1625, 0x182437, 0xedf3ff, 0xb9c9e2, 0x455b7b, 0x243653, 0x9fc4ff, 0x344f7b,
                0x285ddb, 0x869ab7,
            )
        } else {
            (
                0xf6f9ff, 0xffffff, 0x172e54, 0x556989, 0xc7d7f4, 0xeaf1ff, 0x1854cf, 0xdae7ff,
                0x245ff0, 0x8192ac,
            )
        };
        let white = 0xffffff;
        let busy = BUSY.get();
        let enabled = !busy && self.len > 0;
        self.hits.clear();
        let mut fields = [None; EDIT_COUNT];
        let mut video = None;
        let row = if self.dark { 2 } else { 1 };
        macro_rules! text {
            ($r:expr,$s:expr,$size:expr,$b:expr,$col:expr,$align:expr) => {
                c.text($r, $s, $size, $b, $col, $align)
            };
        }
        macro_rules! icon {
            ($n:expr,$a:expr,$row:expr) => {
                if let Some(p) = &self.icons {
                    c.picture(p, $a, Some(($n, $row)), false)
                }
            };
        }
        macro_rules! hit {
            ($a:expr,$r:expr) => {{
                let a = $a;
                let r = $r;
                if a != A::None {
                    self.hits.push((r, a));
                    if self.focus == a && GetFocus() == self.w {
                        DrawFocusRect(c.dc, &c.rect(inset(r, 2)));
                    }
                }
            }};
        }
        macro_rules! button {
            ($a:expr,$r:expr,$s:expr,$col:expr,$fill:expr,$ico:expr) => {{
                let act = $a;
                let r: Area = $r;
                let [x, y, b, d] = r;
                let label: &str = $s;
                let color = if act == A::None { disabled } else { $col };
                let fill = if act != A::None && self.hover == act {
                    if $fill == blue {
                        0x184ac2
                    } else {
                        active
                    }
                } else {
                    $fill
                };
                if fill != 0 {
                    c.fill(r, 9, fill);
                }
                let i: i32 = $ico;
                let size = if d >= 45 { 15 } else { 13 };
                let mut box_text = r;
                let mut align = DT_CENTER;
                if i >= 0 {
                    let gap = if label.is_empty() { 0 } else { 10 };
                    let tw = c.measure(label, size).min(b - 18 - gap - 8).max(0);
                    let start = x + (b - tw - 18 - gap) / 2;
                    icon!(
                        i,
                        [start, y + (d - 18) / 2, 18, 18],
                        if color == white || color == fg && self.dark {
                            0
                        } else {
                            row
                        }
                    );
                    box_text = [start + 18 + gap, y, (x + b - start - 18 - gap).max(0), d];
                    align = 0;
                }
                if !label.is_empty() {
                    text!(box_text, label, size, true, color, align);
                }
                hit!(act, r);
            }};
        }
        macro_rules! field {
            ($i:expr,$r:expr,$on:expr,$hint:expr) => {{
                let i = $i;
                let r = $r;
                let [x, y, b, d]: Area = r;
                let focus = GetFocus() == self.edits[i];
                c.fill(r, 10, if focus { 0x6395ff } else { line });
                c.fill(inset(r, if focus { 2 } else { 1 }), 9, panel);
                let area = if i == LINK {
                    [x + 44, y + 6, b - 179, d - 12]
                } else {
                    inset(r, 9)
                };
                let val = self.read(i);
                if $on {
                    fields[i] = Some(if i == LINKS {
                        area
                    } else {
                        [area[0], y + (d - 21) / 2, area[2], 21]
                    });
                    hit!(A::Edit(i), area);
                }
                if !$on
                    || self.menu != A::None
                    || self.dialog != A::None && i != LINKS
                    || val.is_empty() && !focus
                {
                    text!(
                        area,
                        if val.is_empty() { $hint } else { &val },
                        14,
                        false,
                        if $on { dim } else { disabled },
                        0
                    );
                    if val.is_empty() && !focus && i != LINKS {
                        fields[i] = None;
                    }
                }
            }};
        }
        macro_rules! select {
            ($a:expr,$r:expr,$s:expr) => {{
                let r = $r;
                let [x, y, b, d]: Area = r;
                let col = if $a == A::None { disabled } else { fg };
                c.fill(
                    r,
                    10,
                    if self.hover == $a && $a != A::None {
                        accent
                    } else {
                        line
                    },
                );
                c.fill(inset(r, 1), 9, panel);
                text!([x + 11, y, b - 32, d], $s, 13, true, col, 0);
                text!([x + b - 22, y - 2, 20, d], "⌄", 16, true, col, DT_CENTER);
                hit!($a, r);
            }};
        }
        macro_rules! rail {
            ($r:expr,$a:expr,$lo:expr,$hi:expr,$two:expr) => {{
                let r: Area = $r;
                let [x, y, b, d] = r;
                let l = x + 9;
                let b = b - 18;
                let mid = y + d / 2;
                let first = l + ((b as f64) * $lo).round() as i32;
                let last = l + ((b as f64) * $hi).round() as i32;
                c.fill([l, mid - 2, b, 5], 2, line);
                c.fill(
                    [first, mid - 2, last - first, 5],
                    2,
                    if c.dark { 0x739cdc } else { blue },
                );
                for u in [last, first].into_iter().take(if $two { 2 } else { 1 }) {
                    let rect = [u - 9, mid - 12, 18, 25];
                    c.fill(rect, 7, blue);
                    c.fill(inset(rect, 3), 4, if $a == A::None { dim } else { white });
                }
                hit!($a, r);
            }};
        }
        c.fill([0, 0, w + 2, h + 2], 0, bg);
        let margin = (w * 4 / 100).max((w - 1030) / 2);
        let width = w - margin * 2;
        let right = w - margin;
        let left = (width - 29) * 6 / 11;
        let x = margin + left + 29;
        let b = right - x;
        if !self.full {
            c.fill([0, 0, w, 121], 0, panel);
            c.fill([0, 120, w, 1], 0, line);
            if let Some(logo) = &self.logo {
                c.picture(logo, [margin, 14, 37, 37], None, false);
            }
            text!(
                [margin + 47, 12, 190, 41],
                "QuenduDock",
                21,
                true,
                accent,
                0
            );
            let discord = [right - 432, 14, 164, 36];
            c.discord(discord, self.hover == A::Discord);
            text!(
                [right - 393, 14, 118, 36],
                "Join the Discord",
                14,
                true,
                white,
                DT_CENTER
            );
            hit!(A::Discord, discord);
            button!(
                if busy { A::None } else { A::Batch },
                [right - 254, 15, 55, 34],
                "Batch",
                accent,
                0,
                -1
            );
            button!(
                if dockable { A::Sidebar } else if busy { A::None } else { A::History },
                [right - 198, 15, 64, 34],
                "History",
                accent,
                if sidebar { active } else { 0 },
                -1
            );
            select!(A::Theme, [right - 131, 15, 94, 34], THEMES[self.theme]);
            button!(A::Settings, [right - 35, 15, 35, 34], "", accent, 0, 3);
            c.fill([margin, 62, width, 44], 13, soft);
            let mut u = w / 2 - 238;
            for (i, (s, size, ic)) in [
                ("Video", 92, 1),
                ("Transcripts", 132, 2),
                ("Compression", 144, 0),
                ("Slides", 102, 7),
            ]
            .into_iter()
            .enumerate()
            {
                let selected = self.tab == i;
                button!(
                    if busy { A::None } else { A::Tab(i) },
                    [u, 66, size, 36],
                    s,
                    if selected && c.dark {
                        white
                    } else if selected {
                        accent
                    } else {
                        fg
                    },
                    if selected {
                        if c.dark {
                            active
                        } else {
                            panel
                        }
                    } else {
                        0
                    },
                    ic
                );
                u += size + 2;
            }
            let footer = if self.tab == 2 { 540 } else { 564 };
            let footer = footer + (h - 688).clamp(0, 200) / 2;
            if self.tab != 2 {
                let channel = self.tab == 1;
                let slides = self.tab == 3;
                let bulk = channel && transcripts::channel(&self.link[1]).is_some();
                text!(
                    [margin, 143, 200, 24],
                    if channel {
                        "Video or channel link"
                    } else if slides {
                        "Slideshow link"
                    } else {
                        "Video link"
                    },
                    14,
                    true,
                    fg,
                    0
                );
                text!(
                    [right - 230, 143, 230, 24],
                    if slides {
                        "TikTok photos"
                    } else if channel {
                        "YouTube · Shorts · TikTok"
                    } else {
                        "YouTube · Shorts · TikTok"
                    },
                    13,
                    false,
                    dim,
                    DT_RIGHT
                );
                field!(
                    LINK,
                    [margin, 174, width, 52],
                    !busy,
                    if channel {
                        "Paste a video link, YouTube channel or @handle"
                    } else if slides {
                        "Paste a TikTok photo post or share link"
                    } else {
                        "Paste a YouTube or TikTok link"
                    }
                );
                icon!(4, [margin + 16, 191, 18, 18], row);
                if !self.link[self.tab].is_empty() {
                    button!(
                        if busy { A::None } else { A::Clear },
                        [right - 126, 181, 28, 38],
                        "×",
                        accent,
                        0,
                        -1
                    );
                }
                button!(
                    if busy { A::None } else { A::Paste },
                    [right - 94, 181, 87, 38],
                    "Paste",
                    if c.dark { dim } else { accent },
                    soft,
                    5
                );
                let y = 251;
                let fh = footer - y - 93;
                if slides {
                    if let Some(p) = &self.art {
                        c.picture(p, [margin, y, left, fh], None, true);
                    }
                    text!(
                        [margin, y + fh + 10, left, 26],
                        "TikTok slideshows",
                        16,
                        true,
                        fg,
                        0
                    );
                    text!(
                        [margin, y + fh + 36, left, 22],
                        "Save public photo posts in their original order.",
                        13,
                        false,
                        dim,
                        0
                    );
                    text!([x, y, b, 34], "Image archive", 19, true, fg, 0);
                    for (i, (a, v)) in [
                        ("Format", "ZIP"),
                        ("Filenames", "001, 002, 003 …"),
                        ("Images", "Original file types"),
                    ]
                    .iter()
                    .enumerate()
                    {
                        let yy = y + 48 + i as i32 * 44;
                        text!([x, yy, 110, 37], a, 14, false, dim, 0);
                        text!([x + 110, yy, b - 110, 37], v, 14, true, fg, DT_RIGHT);
                        c.fill([x, yy + 39, b, 1], 0, line);
                    }
                    text!(
                        [x, y + 200, b, 23],
                        "If a share link fails, paste the full photo URL.",
                        13,
                        false,
                        dim,
                        0
                    );
                } else if channel && !bulk {
                    c.fill([margin, y, left, footer - y - 22], 16, soft);
                    if self.body.is_empty() {
                        icon!(2, [margin + 23, y + 24, 22, 22], row);
                        text!(
                            [margin + 55, y + 19, left - 72, 32],
                            "Transcript preview",
                            17,
                            true,
                            fg,
                            0
                        );
                        for (i, t) in [
                            "Paste a YouTube video, Short or TikTok video.",
                            "Preview, copy or save the available captions.",
                            "",
                            "Paste a channel link or @handle to choose",
                            "recent uploads or the entire channel.",
                        ]
                        .iter()
                        .enumerate()
                        {
                            text!(
                                [margin + 22, y + 65 + i as i32 * 23, left - 40, 22],
                                t,
                                13,
                                false,
                                dim,
                                0
                            );
                        }
                        button!(
                            if busy { A::None } else { A::PreviewText },
                            [margin + 22, y + 201, 175, 40],
                            "Preview transcript",
                            accent,
                            panel,
                            -1
                        );
                    } else {
                        field!(
                            START,
                            [margin + 14, y + 13, left - 28, 39],
                            !busy,
                            "Search transcript"
                        );
                        let query = self.read(START).to_lowercase();
                        let lines = self
                            .body
                            .lines()
                            .filter(|l| query.is_empty() || l.to_lowercase().contains(&query))
                            .collect::<Vec<_>>();
                        for (i, l) in lines.iter().skip(self.offset).take(6).enumerate() {
                            text!(
                                [margin + 19, y + 63 + i as i32 * 25, left - 38, 24],
                                l,
                                13,
                                false,
                                fg,
                                0
                            );
                        }
                        text!(
                            [margin + 19, y + 224, left - 190, 32],
                            &format!("{} lines", lines.len()),
                            13,
                            false,
                            dim,
                            0
                        );
                        if self.offset > 0 {
                            button!(
                                A::Back,
                                [margin + left - 166, y + 224, 70, 32],
                                "Back",
                                accent,
                                panel,
                                -1
                            );
                        }
                        if self.offset + 6 < lines.len() {
                            button!(
                                A::More,
                                [margin + left - 88, y + 224, 70, 32],
                                "Next",
                                accent,
                                panel,
                                -1
                            );
                        }
                    }
                    text!([x, y, b, 30], "Export format", 17, true, fg, 0);
                    let half = (b - 10) / 2;
                    for (i, t) in ["Text", "PDF", "Word (.docx)", "Markdown"]
                        .iter()
                        .enumerate()
                    {
                        let selected = self.doc == i;
                        button!(
                            if busy { A::None } else { A::Doc(i) },
                            [
                                x + i as i32 % 2 * (half + 10),
                                y + 41 + i as i32 / 2 * 49,
                                half,
                                41
                            ],
                            t,
                            if selected { white } else { fg },
                            if selected { blue } else { soft },
                            -1
                        );
                    }
                    button!(
                        if busy { A::None } else { A::Timed },
                        [x, y + 148, b, 38],
                        if self.timed {
                            "Timestamps on"
                        } else {
                            "Timestamps off"
                        },
                        accent,
                        if self.timed { active } else { panel },
                        -1
                    );
                    button!(
                        if busy { A::None } else { A::CopyText },
                        [x, y + 200, b, 44],
                        "Copy to clipboard",
                        accent,
                        soft,
                        5
                    );
                } else if channel {
                    c.fill([margin, y, left, footer - y - 25], 16, soft);
                    icon!(7, [margin + 21, y + 23, 20, 20], row);
                    text!(
                        [margin + 50, y + 17, left - 68, 30],
                        if self.link[1].is_empty() {
                            "Your channel"
                        } else {
                            &self.link[1]
                        },
                        14,
                        true,
                        fg,
                        0
                    );
                    let resume = if busy { None } else { self.current_job() };
                    if let Some((goal,saved)) = resume {
                        text!([margin+22,y+52,left-44,27], &format!("{saved} of {goal} saved • {} remaining",goal-saved),14,true,accent,0);
                        text!([margin+22,y+83,left-44,24],"Resume skips the files you already saved.",13,false,dim,0);
                    } else if self.files.is_empty() {
                        text!(
                            [margin + 22, y + 54, left - 44, 32],
                            "Saved transcripts will appear here as they finish.",
                            13,
                            false,
                            dim,
                            0
                        );
                    }
                    for (i, s) in self.files.iter().filter(|_| resume.is_none()).enumerate() {
                        let v = y + 60 + i as i32 * 35;
                        icon!(2, [margin + 22, v, 18, 18], row);
                        text!([margin + 50, v - 3, left - 64, 24], s, 13, false, fg, 0);
                    }
                    text!([x, y, b, 31], "Channel transcripts", 19, true, fg, 0);
                    text!([x,y+44,100,38], "Save",14,false,fg,0);
                    let (label, preset) = SCOPES[self.scope];
                    let custom = preset.is_none();
                    let left = if custom { 75 } else { 100 };
                    let width = if custom { 125 } else { b-left };
                    select!(if busy { A::None } else { A::Scope }, [x+left,y+44,width,38], label);
                    if custom {
                        field!(COUNT, [x+210,y+44,b-210,38], !busy, "e.g. 37");
                    }
                    for (i,(name,val)) in [("Format","Plain text (.txt)"),("Captions","Manual or automatic"),("Language","English if available")].iter().enumerate() {
                        let yy = y+93+i as i32*36;
                        text!([x,yy,82,35],name,13,false,dim,0);
                        text!([x+82,yy,b-82,35],val,13,true,fg,DT_RIGHT);
                        c.fill([x,yy+35,b,1],0,line);
                    }
                    text!([x,y+214,b,21],"Each new TXT counts toward your total.",13,false,dim,0);
                    text!([x,y+236,b,21],"Skips saved files and missing captions.",13,false,dim,0);
                } else {
                    let frame = [margin, y, left, fh];
                    c.fill(frame, 16, 0x132647);
                    if self.player.is_some() {
                        video = Some(frame);
                    } else {
                        if let Some(p) = self.cover.as_ref().or(self.art.as_ref()) {
                            c.picture(p, frame, None, self.cover.is_none());
                        }
                        if enabled {
                            button!(
                                A::Play,
                                [margin + left / 2 - 75, y + fh / 2 - 22, 150, 44],
                                "Play preview",
                                accent,
                                panel,
                                6
                            );
                        }
                    }
                    let has = self.len > 0;
                    let show_frame = self.player.is_some();
                    let caption_width = if show_frame { left - 118 } else { left };
                    if show_frame {
                        button!(if busy { A::None } else { A::Frame },[margin+left-110,y+fh+16,110,37],"Save frame",accent,soft,-1);
                    }
                    text!(
                        [margin, y + fh + 11, caption_width, 24],
                        if has {
                            &self.title
                        } else {
                            "Your preview will appear here"
                        },
                        16,
                        true,
                        fg,
                        0
                    );
                    let note = if show_frame { format!("{}  ·  {}p PNG",clock(self.pos),self.res.first().copied().unwrap_or_default()) } else if has {
                        format!("{}  ·  Preview uses a temporary copy.", clock(self.len))
                    } else {
                        "Paste a link to see the video and available qualities.".into()
                    };
                    text!([margin, y + fh + 36, caption_width, 22], &note, 13, false, dim, 0);
                    let half = (b - 10) / 2;
                    let r = x + half + 10;
                    for (i, s) in ["Quality", "Export", "Start", "End"]
                        .into_iter()
                        .enumerate()
                    {
                        text!(
                            [
                                if i % 2 == 0 { x } else { r },
                                y + i as i32 / 2 * 87,
                                half,
                                21
                            ],
                            s,
                            14,
                            true,
                            if enabled { fg } else { dim },
                            0
                        );
                    }
                    let q = self
                        .res
                        .get(self.quality)
                        .map(|v| {
                            format!(
                                "{v}p{}",
                                if self.quality == 0 {
                                    " · Best available"
                                } else {
                                    ""
                                }
                            )
                        })
                        .unwrap_or("Best available".into());
                    select!(
                        if enabled && self.format != 2 {
                            A::Quality
                        } else {
                            A::None
                        },
                        [x, y + 26, half, 44],
                        &q
                    );
                    select!(
                        if enabled { A::Format } else { A::None },
                        [r, y + 26, half, 44],
                        FORMATS[self.format]
                    );
                    field!(START, [x, y + 113, half, 44], enabled, "0:00");
                    field!(END, [r, y + 113, half, 44], enabled, "Full length");
                    let len = self.len.max(1) as f64;
                    rail!(
                        [x - 1, y + 166, b + 2, 32],
                        if enabled { A::Rail } else { A::None },
                        self.lo as f64 / len,
                        if has { self.hi as f64 / len } else { 1. },
                        true
                    );
                    let selected = self.lo != 0 || self.hi != self.len;
                    let duration = if selected {
                        format!("{} selected", clock(self.hi - self.lo))
                    } else {
                        "Full video".into()
                    };
                    text!([x, y + 200, 72, 22], "0:00", 12, false, dim, 0);
                    text!(
                        [x + 64, y + 200, b - 128, 22],
                        &duration,
                        13,
                        true,
                        accent,
                        DT_CENTER
                    );
                    let total = if has {
                        clock(self.len)
                    } else {
                        "–:––".into()
                    };
                    text!(
                        [right - 80, y + 200, 80, 22],
                        &total,
                        12,
                        false,
                        dim,
                        DT_RIGHT
                    );
                    button!(
                        if enabled { A::Reset } else { A::None },
                        [x - 5, y + 226, 85, 34],
                        "Reset trim",
                        accent,
                        0,
                        -1
                    );
                    button!(
                        if enabled { A::Play } else { A::None },
                        [right - 129, y + 226, 129, 34],
                        "Play selection",
                        accent,
                        0,
                        6
                    );
                    text!(
                        [x, y + 265, b, 24],
                        if selected {
                            "Trimming downloads the full video first."
                        } else {
                            "Drag the handles or enter times to trim a clip."
                        },
                        13,
                        false,
                        dim,
                        0
                    );
                }
            } else {
                let area = [margin, 153, left, footer - 185];
                let mid = area[1] + area[3] / 2;
                let pick = if busy { A::None } else { A::Pick };
                c.fill(area, 16, line);
                c.fill(
                    inset(area, 2),
                    14,
                    if self.hover == A::Pick { active } else { soft },
                );
                hit!(pick, area);
                icon!(1, [margin + left / 2 - 22, mid - 67, 44, 44], row);
                text!(
                    [margin + 14, mid - 14, left - 28, 27],
                    if self.source.is_empty() {
                        "Choose a video"
                    } else {
                        &self.source
                    },
                    17,
                    true,
                    fg,
                    DT_CENTER
                );
                let desc = if self.source.is_empty() {
                    "Browse files on this PC".into()
                } else {
                    format!("{:.2} MB", self.bytes as f64 / 1e6)
                };
                text!(
                    [margin, mid + 16, left, 24],
                    &desc,
                    13,
                    false,
                    dim,
                    DT_CENTER
                );
                if !self.source.is_empty() {
                    text!(
                        [margin, mid + 48, left, 25],
                        "Change video",
                        14,
                        true,
                        accent,
                        DT_CENTER
                    );
                }
                text!([x, 165, b - 110, 42], "Maximum size (MB)", 14, true, fg, 0);
                field!(MB, [right - 105, 165, 105, 42], !busy, "");
                let m = self.read(MB).parse::<u64>().unwrap_or(0);
                rail!(
                    [x - 6, 218, b + 12, 32],
                    if busy { A::None } else { A::Size },
                    0.,
                    mb_fraction(m),
                    false
                );
                text!([x, 252, 95, 20], "1 MB", 12, false, dim, 0);
                text!(
                    [right - 100, 252, 100, 20],
                    "2,000 MB",
                    12,
                    false,
                    dim,
                    DT_RIGHT
                );
                for (i, n) in [9, 19, 24, 49, 99].into_iter().enumerate() {
                    let bw = (b + 5) / 5;
                    button!(
                        if busy { A::None } else { A::Preset(n) },
                        [x + i as i32 * bw, 286, bw - 5, 34],
                        &format!("{n} MB"),
                        if n == m { white } else { accent },
                        if n == m { blue } else { soft },
                        -1
                    );
                }
                c.fill([x, 343, b, 43], 12, soft);
                for (i, name) in MODES.iter().enumerate() {
                    let bw = (b - 8) / 3;
                    button!(
                        if busy { A::None } else { A::Mode(i) },
                        [x + 4 + i as i32 * bw, 347, bw, 35],
                        name,
                        if i == self.mode { white } else { fg },
                        if i == self.mode { blue } else { 0 },
                        -1
                    );
                }
                text!(
                    [x, 393, b, 24],
                    [
                        "Lower CPU use for slower PCs.",
                        "Moderate CPU use for everyday compression.",
                        "Faster compression with higher CPU use."
                    ][self.mode],
                    13,
                    false,
                    dim,
                    0
                );
                let estimate = if !(1..=2000).contains(&m) {
                    "Enter a whole number from 1 to 2,000 MB.".into()
                } else if self.source.is_empty() {
                    "Enter up to 2,000 MB. Smaller files may lose detail.".into()
                } else if self.bytes <= m * 1000000 {
                    "Already within the limit. No compression needed.".into()
                } else {
                    format!(
                        "Reduce by at least {:.0}%. Smaller files may lose detail.",
                        (100. - m as f64 * 1e8 / self.bytes as f64).ceil()
                    )
                };
                text!([x, 443, b, 24], &estimate, 13, false, dim, 0);
                text!(
                    [x, 474, b, 24],
                    "MP4 · Processed on this PC · Original kept",
                    13,
                    false,
                    dim,
                    0
                );
            }
            c.fill([margin, footer, width, 1], 0, line);
            text!([margin, footer + 16, 150, 22], "Save to", 14, true, fg, 0);
            icon!(7, [margin, footer + 44, 18, 18], row);
            let path = DIR.with_borrow(|p| {
                #[cfg(feature = "store")]
                if let Some(home) = std::env::var_os("USERPROFILE") {
                    if let Ok(relative) = p.strip_prefix(home) {
                        return Path::new("%USERPROFILE%").join(relative).display().to_string();
                    }
                }
                p.display().to_string()
            });
            let dw = (path.chars().count() as i32 * 7 + 6).min(width - 378);
            text!(
                [margin + 25, footer + 38, dw, 30],
                &path,
                13,
                false,
                fg,
                DT_PATH_ELLIPSIS
            );
            button!(
                if busy { A::None } else { A::Change },
                [margin + dw + 28, footer + 38, 68, 31],
                "Change",
                accent,
                0,
                -1
            );
            button!(
                A::Open,
                [margin + dw + 100, footer + 38, 30, 31],
                "",
                accent,
                0,
                8
            );
            let resume_label = self.current_job().map(|(goal,saved)|format!("Resume • {} left",goal-saved));
            let action = match self.tab {
                2 if self.source.is_empty() => "Choose video",
                2 => "Compress MP4",
                1 if transcripts::channel(&self.link[1]).is_some() => resume_label.as_deref().unwrap_or("Download transcripts"),
                1 => [
                    "Download TXT",
                    "Download PDF",
                    "Download Word",
                    "Download Markdown",
                ][self.doc],
                3 => "Download ZIP",
                _ if self.len == 0 => "Check link",
                _ => ["Download MP4", "Save silent MP4", "Save MP3"][self.format],
            };
            let m = self.read(MB).parse::<u64>().unwrap_or(0);
            let off = self.tab == 2
                && !self.source.is_empty()
                && (!(1..=2000).contains(&m) || self.bytes <= m * 1000000);
            if busy {
                button!(
                    A::Go,
                    [right - 135, footer + 19, 135, 49],
                    "Cancel",
                    if c.dark { 0xffd2c9 } else { 0xa03928 },
                    if c.dark { 0x602f34 } else { 0xffebe6 },
                    -1
                );
                c.fill([margin, footer + 77, width, 5], 2, soft);
                c.fill(
                    [
                        margin,
                        footer + 77,
                        (width as f64 * self.pct.clamp(0., 100.) / 100.) as i32,
                        5,
                    ],
                    2,
                    blue,
                );
            } else {
                button!(
                    if off { A::None } else { A::Go },
                    [right - 238, footer + 19, 238, 49],
                    action,
                    white,
                    if off { soft } else { blue },
                    if self.tab == 2 {
                        0
                    } else if self.tab == 0 && self.len == 0 {
                        4
                    } else {
                        9
                    }
                );
            }
            text!(
                [margin, footer + 83, width, 24],
                &self.msg,
                13,
                false,
                if self.error {
                    if c.dark {
                        0xffada5
                    } else {
                        0xaa3426
                    }
                } else {
                    dim
                },
                0
            );
        } else {
            video = Some([0, 0, w, h]);
        }

        if let Some([l, t, v, d]) = video {
            let y = t + d - 40;
            c.fill([l, y, v, 40], 0, 0x182437);
            let extra = if self.full { 110 } else { 0 };
            if self.full {
                button!(if busy { A::None } else { A::Frame },[l+v-235,y+2,100,36],"Save frame",accent,soft,-1);
            }

            button!(
                A::Pause,
                [l + 2, y + 2, 43, 35],
                if self.playing { "Ⅱ" } else { "▶" },
                white,
                0,
                -1
            );
            let stamp = clock(self.pos / 1000 * 1000);
            text!([l + 48, y, 57, 40], &stamp, 12, false, white, 0);
            rail!(
                [l + 104, y + 3, v - 235 - extra, 34],
                A::Seek,
                0.,
                self.pos.min(self.len) as f64 / self.len.max(1) as f64,
                false
            );
            rail!(
                [l + v - 128, y + 3, 80, 34],
                A::Volume,
                0.,
                self.volume as f64 / 100.,
                false
            );
            button!(A::Full, [l + v - 45, y + 3, 43, 34], "⛶", white, 0, -1);
            video = Some([l, t, v, d - 40]);
        }
        if sidebar {
            let x = w+16;
            let b = 240;
            c.fill([w,0,274,h+2],0,panel);
            c.fill([w,0,1,h],0,line);
            text!([x,14,b-40,36],"Download history",18,true,fg,0);
            button!(A::Sidebar,[x+b-32,16,32,32],"×",accent,soft,-1);
            text!([x,53,b,24],if self.note.is_empty() {"Open shows the file in Explorer."} else {&self.note},13,false,dim,0);
            if self.history.is_empty() {
                c.fill([x,94,b,100],12,soft);
                text!([x,112,b,26],"No downloads yet",15,true,fg,DT_CENTER);
                text!([x,140,b,24],"Saved files will appear here.",13,false,dim,DT_CENTER);
            } else {
                for (j,p) in self.history.iter().enumerate().skip(self.page*8).take(8) {
                    let y = 88+(j%8) as i32*59;
                    c.fill([x,y,b,1],0,line);
                    let name = p.file_stem().unwrap_or_default().to_string_lossy();
                    // Keep distinguishing copy numbers and video IDs visible.
                    let name = if c.measure(&name,13) > b-68 {
                        let chars: Vec<_> = name.chars().collect();
                        let mut n = chars.len().min(36);
                        loop {
                            let end = (n/3).max(1);
                            let label = format!("{}…{}",chars[..n-end].iter().collect::<String>(),
                                chars[chars.len()-end..].iter().collect::<String>());
                            if n <= 2 || c.measure(&label,13) <= b-68 { break label; }
                            n -= 1;
                        }
                    } else { name.into_owned() };
                    let kind = p.extension().unwrap_or_default().to_string_lossy().to_uppercase();
                    let folder = p.parent().and_then(|v| v.file_name()).unwrap_or_default().to_string_lossy();
                    text!([x,y+9,b-65,23],&name,13,true,fg,0);
                    text!([x,y+32,b-65,21],&format!("{kind}  ·  {folder}"),12,false,dim,0);
                    button!(A::File(j),[x+b-58,y+16,58,32],"Open",accent,soft,-1);
                }
                c.fill([x,h-63,b,1],0,line);
                let count = self.history.len();
                text!([x,h-50,96,34],&format!("{}–{} of {}", self.page*8+1, count.min((self.page+1)*8),count),12,false,dim,0);
                if count>8 {
                    button!(if self.page>0 {A::Prev} else {A::None},[x+96,h-50,80,34],"Previous",accent,soft,-1);
                    button!(if count>(self.page+1)*8 {A::Next} else {A::None},[x+181,h-50,59,34],"Next",accent,soft,-1);
                }
                button!(if busy {A::None} else {A::History},[x,h-101,b,30],"Manage history",accent,0,-1);
            }
        }
        if self.dialog != A::None {
            let w = self.width;
            fields = [None; EDIT_COUNT];
            video = None;
            self.hits.clear();
            c.backdrop(w, h, self.dialog == A::Offer);
            let wide = matches!(self.dialog, A::Batch | A::History);
            let dw = if wide { 540 } else { 416 };
            let dh = match self.dialog {
                A::Offer => 265,
                A::History => 480,
                A::Batch => 415,
                _ => 390,
            };
            let l = (w - dw) / 2;
            let t = (h - dh) / 2;
            let x = l + 24;
            let b = dw - 48;
            let r = x + b;
            c.fill([l - 2, t - 2, dw + 4, dh + 4], 20, line);
            c.fill([l, t, dw, dh], 18, panel);
            let title = match self.dialog {
                A::Batch => "Batch download",
                A::History => "Download history",
                A::Offer => "🎉  Your update is ready!",
                _ => concat!("QuenduDock   v", env!("CARGO_PKG_VERSION")),
            };
            text!([x, t + 17, b - 62, 36], title, 19, true, fg, 0);
            if self.dialog != A::Offer {
                button!(A::Close, [r - 58, t + 17, 58, 36], "Done", accent, 0, -1);
            }
            match self.dialog {
                A::Settings => {
                    if cfg!(any(feature = "store", feature = "private")) {
                        text!([x, t + 65, b, 37], if cfg!(feature = "private") { "Private edition" } else { "Microsoft Store edition" }, 16, true, fg, 0);
                    } else {
                        button!(
                            A::Updates,
                            [x, t + 65, 182, 37],
                            if self.updates {
                                "☑  Automatic updates"
                            } else {
                                "☐  Automatic updates"
                            },
                            fg,
                            soft,
                            -1
                        );
                        if self.ready {
                            button!(
                                A::Offer,
                                [r - 155, t + 65, 155, 37],
                                "Update ready",
                                accent,
                                soft,
                                -1
                            );
                        } else {
                            button!(
                                if self.checking {
                                    A::None
                                } else {
                                    A::CheckUpdates
                                },
                                [r - 173, t + 65, 173, 37],
                                if self.checking {
                                    "Checking…"
                                } else {
                                    "Check for updates"
                                },
                                accent,
                                soft,
                                -1
                            );
                        }
                    }
                    for (i, s) in [
                        if cfg!(any(feature = "store", feature = "private")) {
                            if cfg!(feature = "private") { "Automatic updates are off for this local build." } else { "Manage updates in the Microsoft Store library." }
                        } else if self.checking {
                            "Checking GitHub…"
                        } else if !self.check_status.is_empty() {
                            self.check_status.as_str()
                        } else if self.updates {
                            "New versions install when you close the app."
                        } else {
                            "Check manually to review an update."
                        },
                        "",
                        "No sound removes the audio track from the saved",
                        "MP4. Preview audio is independent.",
                        "",
                        "Playing a preview downloads a temporary copy.",
                        "Trimming downloads the full video before saving",
                        "your clip.",
                    ]
                    .iter()
                    .enumerate()
                    {
                        text!([x, t + 117 + i as i32 * 23, b, 23], s, 14, false, dim, 0);
                    }
                    button!(
                        A::Discord,
                        [x, t + 322, b, 43],
                        "Join our Discord ↗",
                        accent,
                        soft,
                        -1
                    );
                }
                A::Batch => {
                    text!(
                        [x, t + 57, b, 24],
                        "Paste up to 100 links, one per line",
                        14,
                        false,
                        dim,
                        0
                    );
                    field!(LINKS, [x, t + 86, b, 150], true, "");
                    text!([x, t + 240, b, 24], &self.note, 13, false, accent, 0);
                    text!([x, t + 271, 80, 40], "Export", 14, true, fg, 0);
                    select!(
                        A::BatchFormat,
                        [x + 81, t + 271, b - 81, 40],
                        FORMATS[self.batch_format]
                    );
                    button!(A::Queue, [x, t + 338, b, 49], "Start batch", white, blue, 9);
                }
                A::History => {
                    text!(
                        [x, t + 54, b, 24],
                        if self.note.is_empty() {
                            "Open shows the file in Explorer. Clearing history keeps your files."
                        } else {
                            &self.note
                        },
                        13,
                        false,
                        dim,
                        0
                    );
                    if self.history.is_empty() {
                        text!([x, t + 103, b, 32], "No downloads yet.", 14, false, dim, 0);
                    }
                    for (j, p) in self.history.iter().enumerate().skip(self.page * 8).take(8) {
                        let y = t + 87 + (j % 8) as i32 * 40;
                        text!(
                            [x, y, b - 82, 34],
                            &p.file_name().unwrap_or_default().to_string_lossy(),
                            13,
                            false,
                            fg,
                            0
                        );
                        button!(A::File(j), [r - 70, y, 70, 34], "Open", accent, soft, -1);
                    }
                    if !self.history.is_empty() {
                        button!(
                            A::Erase,
                            [x, t + 420, 115, 35],
                            "Clear history",
                            accent,
                            0,
                            -1
                        );
                    }
                    if self.page > 0 {
                        button!(
                            A::Prev,
                            [r - 166, t + 420, 83, 35],
                            "Previous",
                            accent,
                            soft,
                            -1
                        );
                    }
                    if self.history.len() > (self.page + 1) * 8 {
                        button!(A::Next, [r - 77, t + 420, 77, 35], "Next", accent, soft, -1);
                    }
                }
                A::Offer => {
                    for (i, s) in [
                        "QuenduDock will restart to install the new version.",
                        if self.updates {
                            "Choose Later to install when you close the app."
                        } else {
                            "With automatic updates off, Later skips installation."
                        },
                    ]
                    .iter()
                    .enumerate()
                    {
                        text!([x, t + 64 + i as i32 * 22, b, 22], s, 14, false, dim, 0);
                    }
                    button!(
                        A::Install,
                        [x, t + 147, b, 48],
                        "Update & restart 🚀",
                        white,
                        blue,
                        -1
                    );
                    button!(A::Close, [x, t + 204, b, 36], "Later", accent, 0, -1);
                }
                _ => {}
            }
        }
        if self.menu != A::None {
            fields = [None; EDIT_COUNT];
            self.hits.clear();
            let [x, y, b, d] = self.anchor;
            let n = if self.menu == A::Scope { SCOPES.len() } else if self.menu == A::Quality {
                self.res.len()
            } else {
                3
            };
            let b = b.max(107);
            let step = ((h - 16) / n.max(1) as i32).clamp(18, 34);
            let height = step * n as i32 + 8;
            let y = (y + d + 3).min(h - height - 4).max(0);
            c.fill([x, y, b, height], 10, line);
            c.fill([x + 1, y + 1, b - 2, height - 2], 9, panel);
            for i in 0..n {
                let name = match self.menu {
                    A::Scope => SCOPES[i].0.to_owned(),
                    A::Theme => THEMES[i].to_owned(),
                    A::Quality => format!("{}p", self.res[i]),
                    _ => FORMATS[i].to_owned(),
                };
                button!(
                    A::Option(i),
                    [x + 4, y + 4 + i as i32 * step, b - 8, step],
                    &name,
                    fg,
                    0,
                    -1
                );
            }
        }
        for (i, e) in self.edits.into_iter().chain([self.screen]).enumerate() {
            let area = if i == EDIT_COUNT { video } else { fields[i] };
            if let Some(a) = area {
                let r = c.rect(a);
                let mut old = std::mem::zeroed::<RECT>();
                GetWindowRect(e, &mut old);
                MapWindowPoints(null_mut(), self.w, (&mut old as *mut RECT).cast(), 2);
                let moved = (old.left, old.top, old.right, old.bottom)
                    != (r.left, r.top, r.right, r.bottom);
                if moved || IsWindowVisible(e) == 0 {
                    SetWindowPos(
                        e,
                        null_mut(),
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW,
                    );
                    if i == EDIT_COUNT {
                        if let Some(p) = &self.player {
                            p.refresh();
                        }
                    }
                }
            } else if IsWindowVisible(e) != 0 {
                ShowWindow(e, SW_HIDE);
            }
        }
    }
}
