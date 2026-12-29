use super::*;
pub(super) const FORMATS: [&str; 3] = [
    "MP4   ·   H.264 + AAC",
    "MP3   ·   192 kb/s",
    "WAV   ·   PCM 48 kHz",
];

impl App {
    fn footer(&mut self, g: &G, b: Rect, name: &str, action: A) {
        self.button(
            g,
            A::Back,
            rect(b.x + 20., b.bottom() - 54., 106., 34.),
            "Cancel",
            false,
        );
        self.button(
            g,
            action,
            rect(b.right() - 176., b.bottom() - 54., 156., 34.),
            name,
            true,
        );
    }
    pub(super) fn dialog(&mut self, g: &G, b: Rect) {
        let w = b.w - 44.;
        let x = b.x + 22.;
        let y = b.y + 64.;
        let row = |dy, h| rect(x, y + dy, w, h);
        let text = |label: &str, dy: f32| g.text(tr(label), row(dy, 28.), 14., 0xbcbcbc, Left);
        match self.panel.panel {
            Panel::Network => {
                self.modal(g, b, "Open network stream");
                g.text(tr("Network addresses"), row(4., 30.), 16., 0xd4d4d4, Left);
                text(
                    if self.prefs.on(P::AllowNetwork) {
                        "Enter one address per line."
                    } else {
                        "Network streams are disabled in Preferences."
                    },
                    34.,
                );
                let h = (b.h - 344.).clamp(62., 192.);
                self.edit_field(g, Field::Url, row(71., h), "https://…", false);
                g.fill(row(h + 87., 1.), 0x252525, 0., 1.);
                text("Playlist name for this session (optional)", h + 96.);
                self.edit_field(
                    g,
                    Field::StreamTitle,
                    row(h + 135., 34.),
                    "Stream name",
                    false,
                );
                if b.h > 520. {
                    text(
                        "Supported sources   ·   HTTP(S), RTSP, RTMP, RTP, UDP, MMS, SRT and FTP",
                        h + 183.,
                    )
                }
                self.footer(g, b, "Play", A::Stream);
            }
            Panel::Disc => {
                self.modal(g, b, "Open disc");
                text("Disc type", 9.);
                let w = w / 3.;
                for (i, label) in ["DVD", "Blu-ray", "Audio CD"].into_iter().enumerate() {
                    self.button(
                        g,
                        A::DiscMode(i),
                        rect(x + i as f32 * w, y + 49., w - 6., 37.),
                        label,
                        self.disc == i,
                    )
                }
                text("Optical drive", 125.);
                let d = self
                    .optical
                    .get(self.drive)
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| tr("No drive detected").into());
                self.drop_down(
                    g,
                    A::DiscDrive(usize::MAX),
                    rect(x, y + 164., b.w - 103., 36.),
                    &d,
                );
                self.glyph(
                    g,
                    A::Show(Panel::Disc, 0),
                    rect(b.right() - 67., y + 164., 36., 36.),
                    0xe72c,
                    "Refresh",
                    false,
                );
                self.footer(
                    g,
                    b,
                    "Play",
                    if self.optical.is_empty() {
                        A::None
                    } else {
                        A::DiscStart
                    },
                )
            }
            Panel::Capture => {
                self.modal(g, b, "Capture device");
                g.text(
                    tr("Camera preview   ·   DirectShow"),
                    row(0., 34.),
                    17.,
                    0xe3e3e3,
                    Left,
                );
                text(
                    "The preview starts only when you select Start preview.",
                    37.,
                );
                text("Camera name", 82.);
                self.edit_field(
                    g,
                    Field::CaptureDevice,
                    row(112., 35.),
                    "Default camera",
                    false,
                );
                text("Microphone name (optional)", 166.);
                self.edit_field(g, Field::CaptureMic, row(196., 35.), "No microphone", false);
                if b.h > 410. {
                    text("Press S to stop the preview.", 254.)
                }
                self.footer(g, b, "Start preview", A::CaptureStart)
            }
            Panel::Convert => {
                self.modal(g, b, "Convert file");
                let enabled = self.conversion.active.is_none();
                let gap = ((b.h - 175.) / 3.).min(83.);
                for (j, purpose, label, path) in [
                    (
                        0.,
                        Purpose::ConvertSource,
                        "Input file",
                        self.conversion.source.clone(),
                    ),
                    (
                        2.,
                        Purpose::ConvertDest,
                        "Output file",
                        self.conversion.output.clone(),
                    ),
                ] {
                    text(label, j * gap);
                    let field = rect(x, y + j * gap + 31., w - 132., 34.);
                    g.fill(field, 0x090909, 5., 1.);
                    let label = if path.as_os_str().is_empty() {
                        tr("Choose file").to_string()
                    } else {
                        path.display().to_string()
                    };
                    g.text(
                        &label,
                        rect(field.x + 12., field.y, field.w - 24., field.h),
                        14.,
                        0xb4b4b4,
                        Left,
                    );
                    let key = if enabled { A::Browse(purpose) } else { A::None };
                    self.hit(key, field, &label);
                    self.button(
                        g,
                        key,
                        rect(b.right() - 141., field.y, 119., 34.),
                        "Browse…",
                        false,
                    );
                }
                text("Output format", gap);
                self.drop_down(
                    g,
                    if enabled { A::Format(255) } else { A::None },
                    row(gap + 31., 34.),
                    FORMATS[self.conversion.format as usize],
                );
                if let Some(job) = &self.conversion.active {
                    let t = job.progress();
                    g.fill(row(3. * gap + 2., 10.), 0x090909, 4., 1.);
                    g.fill(rect(x, y + 3. * gap + 2., w * t, 10.), g.accent, 4., 1.);
                    if b.h > 430. {
                        text(
                            &format!("{}{:.0}%", tr("Converting   "), 100. * t),
                            3. * gap + 16.,
                        )
                    }
                    self.button(
                        g,
                        A::CancelExport,
                        rect(x, b.bottom() - 54., 150., 34.),
                        "Stop conversion",
                        false,
                    );
                    self.button(
                        g,
                        A::Close,
                        rect(b.right() - 162., b.bottom() - 54., 140., 34.),
                        "Background",
                        true,
                    )
                } else {
                    text(&self.conversion.status, 3. * gap);
                    self.footer(g, b, "Convert", A::Export);
                }
            }
            Panel::Info => self.info(g, b),
            Panel::Help => self.help(g, b),
            Panel::Match => self.matches(g, b),
            Panel::Playlist => self.playlist_dialog(g, b),
            Panel::Onboard => self.welcome(g, b),
            Panel::About => {
                self.modal(g, b, "About");
                let gap = if b.h < 430. { 39. } else { 46. };
                g.icon("title-logo", row(6., 70.), 1., 3., 0);
                g.text(
                    &format!("{APP_NAME} {VERSION}"),
                    row(87., 40.),
                    22.,
                    0xededed,
                    Center,
                );
                for (i, line) in [
                    format!(
                        "libVLC {}   ·   Rust   ·   Windows x64",
                        self.engine.version
                    ),
                    tr("Design  ·  VLC Redesign, Juxtopposed").to_owned(),
                    tr("Animations  ·  ShockGlass, Direct3D 11").to_owned(),
                    "GPL-3.0-only   ·   CC BY 4.0   ·   OFL 1.1".to_string(),
                ]
                .iter()
                .enumerate()
                {
                    g.text(line, row(134. + i as f32 * gap, 30.), 14., 0xafafaf, Center);
                }
                self.button(
                    g,
                    A::Close,
                    rect(b.cx() - 60., b.bottom() - 55., 120., 34.),
                    "Close",
                    true,
                )
            }
            Panel::Jump => {
                self.modal(g, b, "Jump to time");
                text("HH:MM:SS", 2.);
                self.edit_field(g, Field::Jump, row(36., 38.), "00:00:00", false);
                self.footer(g, b, "Go", A::JumpTo)
            }
            Panel::Confirm => {
                self.modal(g, b, &self.prompt.title.clone());
                let message = self.prompt.message.clone();
                let mut words = message.split_whitespace().peekable();
                for i in 0..3 {
                    let mut line = String::new();
                    while let Some(&next) = words.peek() {
                        if !line.is_empty() && g.measure(&format!("{line} {next}"), 14.) >= w {
                            break;
                        }
                        if !line.is_empty() {
                            line.push(' ')
                        }
                        line.push_str(next);
                        words.next();
                    }
                    text(&line, i as f32 * 26.);
                }
                self.footer(g, b, &self.prompt.accept.clone(), A::Confirm)
            }
            _ => {}
        }
    }
    fn info(&mut self, g: &G, b: Rect) {
        self.modal(g, b, "Media information");
        let s = &self.state;
        let d = &s.details;
        let stats = s.stats;
        let values = [
            ("File", self.title()),
            ("Duration", timestamp(s.length, true)),
            ("Video codec", d.video_codec.clone()),
            (
                "Dimensions",
                if d.width > 0 {
                    format!("{} × {} px", d.width, d.height)
                } else {
                    String::new()
                },
            ),
            (
                "Frame rate",
                if d.fps > 0. {
                    format!("{:.2}", d.fps)
                } else {
                    String::new()
                },
            ),
            ("Audio codec", d.audio_codec.clone()),
            (
                "Audio",
                if d.channels > 0 {
                    format!("{}{}{} Hz", d.channels, tr(" ch.  ·  "), d.rate)
                } else {
                    String::new()
                },
            ),
            ("Decoded frames", stats.video.to_string()),
            ("Displayed frames", stats.displayed.to_string()),
            ("Skipped frames", stats.lost.to_string()),
            ("Engine", format!("libVLC {}", self.engine.version)),
        ];
        let area = rect(b.x + 20., b.y + 64., b.w - 40., b.h - 86.);
        let mut y = self.begin_scroll(g, Scroll::Content, area, values.len() as f32 * 42.);
        for (label, value) in values {
            g.text(
                tr(label),
                rect(area.x + 7., y, area.w * 0.43, 42.),
                14.,
                0x999999,
                Left,
            );
            g.text(
                if value.is_empty() { "-" } else { &value },
                rect(area.x + area.w * 0.43, y, area.w * 0.57 - 14., 42.),
                14.,
                0xe0e0e0,
                Right,
            );
            g.fill(rect(area.x, y + 41., area.w - 9., 1.), 0x232323, 0., 1.);
            y += 42.;
        }
        self.end_scroll(g, Scroll::Content)
    }
    fn help(&mut self, g: &G, b: Rect) {
        self.modal(g, b, "Keyboard shortcuts");
        self.edit_field(
            g,
            Field::HelpSearch,
            rect(b.x + 10., b.y + 53., b.w - 211., 34.),
            "Find a shortcut",
            true,
        );
        self.button(
            g,
            A::Reset(Reset::Keys),
            rect(b.right() - 188., b.y + 53., 178., 34.),
            "Restore defaults",
            false,
        );
        let query = self.value(Field::HelpSearch).trim().to_lowercase();
        let r = rect(b.x + 22., b.y + 102., b.w - 44., b.h - 178.);
        g.text(
            tr("Action"),
            rect(r.x, r.y, r.w * 0.45, 35.),
            13.,
            0x969696,
            Left,
        );
        g.text(
            tr("Player shortcut"),
            rect(r.cx(), r.y, r.w * 0.5 - 9., 35.),
            13.,
            0x969696,
            Center,
        );
        g.fill(rect(r.x, r.y + 38., r.w, 1.), 0x232323, 0., 1.);
        let list = rect(r.x, r.y + 42., r.w, r.h - 42.);
        let mut total = 0.;
        let mut group = "";
        let mut rows = vec![];
        for (i, &(section, action, _, _)) in keys::KEYS.iter().enumerate() {
            let binding = keys::label(self.keys[i]);
            if !query.is_empty()
                && !format!("{} {binding} {}", tr(action), tr(section))
                    .to_lowercase()
                    .contains(&query)
            {
                continue;
            }
            if section != group {
                group = section;
                total += 51.
            }
            rows.push((i, section, action, binding));
            total += 46.;
        }
        let mut y = self.begin_scroll(g, Scroll::Content, list, total);
        group = "";
        for (i, section, action, binding) in rows {
            if group != section {
                group = section;
                g.text(tr(section), rect(r.x, y, r.w, 51.), 15., 0xc4c4c4, Left);
                y += 51.
            }
            if y + 45. >= list.y && y < list.bottom() {
                g.text(
                    tr(action),
                    rect(r.x + 3., y, r.w * 0.49, 46.),
                    14.,
                    0xc5c5c5,
                    Left,
                );
                let item = rect(r.cx(), y + 6., r.w * 0.5 - 12., 34.);
                let key = A::EditKey(i);
                self.hit(key, item, "Click, then press the new shortcut");
                let editing = self.recording == Some(i);
                g.fill(item, 0x090909, 5., 1.);
                if editing || self.hot == key {
                    g.stroke(item, g.accent, 5., 0.85)
                }
                g.text(
                    if editing {
                        tr("Press keys…")
                    } else {
                        &binding
                    },
                    item,
                    14.,
                    0xdedede,
                    Center,
                );
                g.glyph(
                    0xe70f,
                    rect(item.right() - 32., item.y, 27., 34.),
                    14.,
                    0x868686,
                    1.,
                );
            }
            y += 46.;
        }
        self.end_scroll(g, Scroll::Content);
        let note = if self.recording.is_some() {
            "Esc cancels. Delete clears the shortcut."
        } else {
            "Click a shortcut to change it."
        };
        g.text(
            tr(note),
            rect(b.x + 22., b.bottom() - 54., b.w - 196., 34.),
            13.,
            0xa0a0a0,
            Left,
        );
        self.button(
            g,
            A::Close,
            rect(b.right() - 132., b.bottom() - 54., 112., 34.),
            "Done",
            true,
        )
    }

    fn matches(&mut self, g: &G, b: Rect) {
        self.modal(g, b, "Match subtitles to queue");
        let n = self.transfer.matches.len();
        let count = format!("{}{n}", tr("Matched files   ·   "));
        g.text(
            &count,
            rect(b.x + 21., b.y + 53., 170., 35.),
            14.,
            0xc9c9c9,
            Left,
        );
        self.button(
            g,
            A::StartMatch,
            rect(b.x + 197., b.y + 53., 183., 35.),
            "Choose folder…",
            false,
        );
        let area = rect(b.x + 18., b.y + 102., b.w - 36., b.h - 180.);
        let y = self.begin_scroll(g, Scroll::Content, area, n as f32 * 46.);
        if n == 0 {
            g.text(tr("No matches found."), area, 14., 0xa8a8a8, Center)
        }
        for i in self.rows(Scroll::Content, 46., n) {
            let row = rect(area.x, y + i as f32 * 46., area.w - 9., 44.);
            self.hit(A::Match(i), row, "");
            let (idx, file, enabled) = &self.transfer.matches[i];
            let Some(item) = self.queue.items.get(*idx) else {
                continue;
            };
            let box_ = rect(row.x + 5., row.cy() - 10., 20., 20.);
            g.fill(box_, 0x181818, 5., 1.);
            g.stroke(box_, 0x505050, 5., 1.);
            if *enabled {
                g.check(box_, g.accent, 1.)
            }
            g.text(
                &item.name,
                rect(row.x + 46., row.y, row.w * 0.5 - 61., row.h),
                14.,
                0xbcbcbc,
                Left,
            );
            g.text(
                &display_name(file),
                rect(row.cx(), row.y, row.w * 0.5 - 12., row.h),
                14.,
                0xcccccc,
                Left,
            );
        }
        self.end_scroll(g, Scroll::Content);
        self.footer(g, b, "Apply", A::ApproveMatch)
    }
    fn playlist_dialog(&mut self, g: &G, b: Rect) {
        self.modal(g, b, "New playlist");
        self.edit_field(
            g,
            Field::PlaylistName,
            rect(b.x + 21., b.y + 62., b.w - 235., 34.),
            "Playlist name",
            false,
        );
        self.button(
            g,
            A::Browse(Purpose::Enqueue),
            rect(b.right() - 206., b.y + 62., 185., 34.),
            "Add files…",
            false,
        );
        let list = rect(b.x + 20., b.y + 112., b.w - 40., b.h - 192.);
        let n = self.playlist.len();
        let y = self.begin_scroll(g, Scroll::Content, list, n as f32 * 40.);
        for i in self.rows(Scroll::Content, 40., n) {
            let r = rect(list.x, y + i as f32 * 40., list.w - 9., 38.);
            g.text(
                &display_name(&self.playlist[i]),
                rect(r.x + 5., r.y, r.w - 50., r.h),
                14.,
                0xcacaca,
                Left,
            );
            self.glyph(
                g,
                A::RemovePlaylist(i),
                rect(r.right() - 34., r.y + 3., 30., 30.),
                0xe711,
                "Remove from playlist",
                false,
            )
        }
        self.end_scroll(g, Scroll::Content);
        self.footer(g, b, "Create playlist", A::CreatePlaylist)
    }
    fn welcome(&mut self, g: &G, b: Rect) {
        let first = self.panel.tab == 0;
        let compact = b.h < 550.;
        g.fill(b, 0x0e0e0e, 12., 1.);
        if first {
            let size = if compact { 58. } else { 115. };
            let logo = b.center(size * 0.85, size).offset(0., -b.h * 0.26);
            let xy = |x: f32, y: f32| (logo.x + x * logo.w, logo.y + y * logo.h);
            g.polygon(
                &[
                    xy(0.446, 0.045),
                    xy(0.56, 0.045),
                    xy(0.6, 0.18),
                    xy(0.4, 0.18),
                ],
                g.accent,
            );
            g.dot(
                logo.cx(),
                logo.y + logo.h * 0.053,
                logo.w * 0.056,
                g.accent,
                1.,
            );
            g.polygon(
                &[
                    xy(0.342, 0.33),
                    xy(0.50, 0.355),
                    xy(0.658, 0.33),
                    xy(0.724, 0.495),
                    xy(0.5, 0.544),
                    xy(0.276, 0.495),
                ],
                g.accent,
            );
            g.polygon(
                &[
                    xy(0.222, 0.641),
                    xy(0.50, 0.716),
                    xy(0.778, 0.641),
                    xy(0.858, 0.867),
                    xy(0.142, 0.867),
                ],
                g.accent,
            );
            g.fill(
                rect(
                    logo.x + logo.w * 0.074,
                    logo.y + logo.h * 0.812,
                    logo.w * 0.852,
                    logo.h * 0.13,
                ),
                g.accent,
                logo.h * 0.035,
                1.,
            );
            g.text(
                tr("Welcome to Betterer Player"),
                b.center(b.w - 48., 44.).offset(0., -b.h * 0.098),
                if compact { 22. } else { 29. },
                0xefefef,
                Center,
            );
            let w = (b.w - 60.).min(596.);
            for (i, s) in [
                "Play videos and music with the built-in VLC engine.",
                "Choose where to start browsing your library.",
            ]
            .into_iter()
            .enumerate()
            {
                g.text(
                    tr(s),
                    b.center(w, 28.).offset(0., i as f32 * 29.),
                    if compact { 14. } else { 16. },
                    0xb8b8b8,
                    Left,
                );
            }
            let line = b.center(w, 35.).offset(0., (b.h * 0.157).max(68.));
            g.fill(rect(line.x, line.y, line.w - 129., 35.), 0x0a0a0a, 5., 1.);
            g.text(
                &self.root(false).display().to_string(),
                rect(line.x + 10., line.y, w - 149., 35.),
                14.,
                0xbcbcbc,
                Left,
            );
            self.button(
                g,
                A::SetRoot(0),
                rect(line.right() - 119., line.y, 119., 35.),
                "Browse…",
                false,
            );
            self.button(
                g,
                A::Skip,
                rect(b.x + 26., b.bottom() - 77., 120., 34.),
                "Skip",
                false,
            )
        } else {
            let display = rect(b.x + 17., b.y + 18., b.w - 34., b.h - 125.);
            g.fill(display, 0x0a0a0a, 6., 1.);
            g.fill(rect(display.x, display.y, display.w, 27.), 0x1b1b1b, 5., 1.);
            g.icon(
                "title-logo",
                rect(display.x + 4., display.y, 28., 27.),
                1.,
                0.72,
                0,
            );
            let title = display
                .center(display.w - 20., 41.)
                .offset(0., -display.h * 0.26);
            g.text(
                tr("Choose a theme and accent color"),
                title,
                if compact { 20. } else { 26. },
                0xe7e7e7,
                Center,
            );
            let size = if compact { 60. } else { 100. };
            let gap = size * 1.55;
            for (i, index) in [1, 0, 2].into_iter().enumerate() {
                let swatch = display
                    .center(size, size)
                    .offset((i as f32 - 1.) * gap, display.h * 0.035);
                self.hit(A::Value(P::Theme, index), swatch.pad(-7.), "");
                g.raw(
                    swatch,
                    if index == 0 { 0x242424 } else { 0xdadada },
                    10.,
                    1.,
                );
                if index == 2 {
                    g.polygon(
                        &[
                            (swatch.x, swatch.y),
                            (swatch.right() - 12., swatch.bottom()),
                            (swatch.x, swatch.bottom()),
                        ],
                        0x242424,
                    )
                }
                if self.prefs[P::Theme] == index {
                    for inset in [-8., -7., -6.] {
                        g.stroke(swatch.pad(inset), g.accent, 13., 1.)
                    }
                }
                g.text(
                    preferences::option(P::Theme, index),
                    rect(swatch.x - 14., swatch.bottom() + 12., size + 28., 28.),
                    15.,
                    0xcacaca,
                    Center,
                );
            }
            let bar = rect(display.x, display.bottom() - 32., display.w, 32.);
            g.fill(bar, 0x1b1b1b, 0., 1.);
            g.icon("play", rect(bar.x + 36., bar.y, 39., 32.), 1., 0.72, 0);
            let seek = rect(bar.x + 93., bar.y + 7., bar.w - 126., 18.);
            g.fill(seek, 0x080808, 4., 1.);
            g.fill(
                rect(seek.x + 2., seek.y + 2., seek.w * 0.25, 14.),
                g.accent,
                3.,
                0.37,
            );
            g.fill(
                rect(seek.x + seek.w * 0.25, seek.y + 2., 6., 14.),
                g.accent,
                3.,
                1.,
            );
            self.colors(g, rect(b.x + 22., b.bottom() - 99., b.w - 317., 72.), true);
            self.button(
                g,
                A::Welcome(0),
                rect(b.right() - 269., b.bottom() - 77., 106., 34.),
                "Back",
                false,
            )
        }
        self.glyph(
            g,
            A::Skip,
            rect(b.right() - 44., b.y + 5., 35., 35.),
            0xe711,
            "Skip",
            false,
        );
        let next = rect(b.right() - 153., b.bottom() - 77., 116., 34.);
        self.hit(if first { A::Welcome(1) } else { A::Skip }, next, "");
        g.fill(next, g.accent, 6., 1.);
        g.label(
            tr(if first { "Next" } else { "Done" }),
            next,
            14.,
            0x101010,
            Center,
            700,
            1.,
        );
    }
}
