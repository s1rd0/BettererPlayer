use super::preferences::option;
use super::*;

impl App {
    pub(super) fn panel_bounds(&self) -> Rect {
        let (w, h) = (self.screen.w, self.screen.h);
        let center =
            |width: f32, height: f32| self.screen.center(width.min(w - 24.), height.min(h - 24.));
        let popover = |height: f32| {
            let h1 = height.min((h - 126.).max(190.));
            let w1 = 400f32.min(w - 40.);
            rect(w - w1 - 20., h - 74. - h1, w1, h1)
        };
        match self.panel.panel {
            Panel::Menu => {
                let ht = 588f32.min(h - 62.);
                rect(
                    self.panel.anchor.x.clamp(9., (w - 385.).max(9.)),
                    (self.panel.anchor.bottom() + 7.).clamp(7., (h - ht - 9.).max(7.)),
                    376f32.min(w - 18.),
                    ht,
                )
            }
            Panel::Tracks(kind) => popover((123. + self.track_height(kind)).min(524.)),
            Panel::Quick | Panel::Queue => popover(946.),
            Panel::Prefs => center(1046., 864.),
            Panel::Browse | Panel::Match | Panel::Help => center(1046., 800.),
            Panel::Network => center(1046., 632.),
            Panel::Playlist => center(1046., 590.),
            Panel::Onboard => center(1090., 760.),
            Panel::Disc | Panel::Capture => center(735., 446.),
            Panel::Convert => center(820., 525.),
            Panel::Info => center(780., 570.),
            Panel::About => center(650., 472.),
            Panel::Confirm => center(484., 226.),
            Panel::Jump => center(470., 232.),
            Panel::None => Rect::default(),
        }
    }
    pub(super) fn show(&mut self, p: Panel, tab: usize, mut origin: Rect) {
        if p == Panel::None {
            self.hide(false);
            return;
        }
        if self.mini {
            self.ops.push(WindowOp::Mini)
        }
        if !origin.valid() {
            origin = self.find(A::Show(p, tab))
        }
        if !origin.valid() {
            origin = self.screen.center(48., 34.)
        }
        self.recording = None;
        self.field = Field::None;
        self.focus = A::None;
        self.click_deadline = 0.;
        self.choice = Choice::default();
        if self.panel.closing && self.panel.panel == p {
            self.panel.motion.toward(1., self.now, self.ms(400.));
            self.panel.closing = false;
            self.panel.tab = tab;
        } else {
            self.panel = Popup {
                panel: p,
                tab,
                anchor: origin,
                ..Popup::default()
            };
            self.panel
                .motion
                .open(self.now, self.ms(if p.modal() { 418. } else { 400. }));
        }
        self.panel.bounds = self.panel_bounds();
        self.tab_motion.direct(1.);
        self.view_motion.direct(1.);
        self.test_motion.direct(1.);
        for sc in [Scroll::Content, Scroll::Left, Scroll::Places, Scroll::Popup] {
            self.scroll(sc).pos = 0.
        }
        match p {
            Panel::Tracks(_) | Panel::Quick => {
                self.engine.send(Command::Refresh);
                if p == Panel::Tracks(Kind::Audio) {
                    self.engine.send(Command::Devices)
                }
            }
            Panel::Prefs => {
                self.page = Page::ALL[tab.min(Page::About as usize)];
                self.edit(Field::PrefSearch).assign("", false);
                self.scroll(Scroll::Left).pos = (tab as f32 * 46. - 340.).max(0.);
            }
            Panel::Queue => {
                if tab == 0 {
                    self.scroll(Scroll::Content).pos =
                        self.queue.index.unwrap_or(0).saturating_sub(3) as f32 * 46.
                }
                self.engine.send(Command::Refresh);
            }
            Panel::Network => {
                self.edit(Field::Url).assign("", false);
                self.edit(Field::StreamTitle).assign("", false);
                self.focus_edit(Field::Url)
            }
            Panel::Help => self.edit(Field::HelpSearch).assign("", false),
            Panel::Jump => {
                let time = timestamp(self.display_time, true);
                self.edit(Field::Jump).assign(time, true);
                self.focus_edit(Field::Jump)
            }
            Panel::Disc => {
                self.optical = files::drives(true);
                self.drive = 0;
            }
            Panel::Playlist => self.focus_edit(Field::PlaylistName),
            Panel::Convert if self.conversion.source.as_os_str().is_empty() => {
                if let Some(item) = self.queue.current()
                    && !is_url(&item.path)
                {
                    self.conversion.source = PathBuf::from(&item.path)
                }
            }
            _ => {}
        }
        self.hot = A::None;
        self.last_activity = self.now;
        self.bars.toward(1., self.now, self.ms(110.));
        self.bar_hidden = false;
        self.dirty = true;
    }
    pub(super) fn hide(&mut self, instant: bool) {
        if self.panel.panel == Panel::Browse {
            self.browser.reader.cancel();
            self.browser.pending = false;
        }
        if self.panel.panel == Panel::Onboard {
            self.prefs.set(P::Welcome, 1);
            self.change()
        }
        self.field = Field::None;
        self.focus = A::None;
        self.choice = Choice::default();
        self.recording = None;
        self.back = None;
        if instant || !self.motion() || self.panel.panel == Panel::None {
            self.panel = Popup::default()
        } else {
            self.panel.closing = true;
            self.panel.motion.toward(0., self.now, self.ms(280.))
        }
        self.last_activity = self.now;
        self.hot = A::None;
        self.dirty = true;
    }
    pub(super) fn back(&mut self) {
        if !self.choice.options.is_empty() {
            self.choice = Choice::default();
            self.dirty = true;
            return;
        }
        if self.panel.panel == Panel::Confirm {
            if self.prompt.parent == Panel::Browse {
                self.browser.overwrite = None
            }
            self.show(self.prompt.parent, self.prompt.tab, self.panel.anchor);
        } else if let Some((parent, tab)) = self.back.take() {
            self.browser.reader.cancel();
            self.browser.pending = false;
            self.show(parent, tab, self.panel.anchor);
        } else {
            self.hide(false)
        }
    }
    pub(super) fn set_tab(&mut self, tab: usize, anchor: Rect) {
        if self.panel.tab == tab {
            return;
        }
        self.test_motion.direct(1.);
        self.previous_tab = self.panel.tab;
        if self.panel.panel == Panel::Queue {
            // Retarget from the current position if another tab is pressed mid-slide.
            self.panel.queue_from = self.queue_position();
            self.panel.queue_scroll[self.previous_tab] = self.scrolls[Scroll::Content as usize].pos;
            self.scroll(Scroll::Content).pos = self.panel.queue_scroll[tab];
        } else {
            self.scroll(Scroll::Content).pos = 0.;
        }
        self.panel.tab = tab;
        self.tab_origin = if anchor.valid() {
            anchor
        } else {
            self.panel.anchor
        };
        let duration = match self.panel.panel {
            Panel::Prefs => 418.,
            Panel::Queue => 260. * (tab as f32 - self.panel.queue_from).abs().sqrt() as f64,
            _ => 300.,
        };
        self.tab_motion.open(self.now, self.ms(duration));
        self.focus = A::None;
        self.field = Field::None;
        self.choice = Choice::default();
        if self.panel.panel == Panel::Prefs {
            self.page = Page::ALL[tab.min(Page::About as usize)]
        }
        self.dirty = true
    }
    pub(super) fn confirm(&mut self, title: &str, message: &str, accept: &str, action: A) {
        self.prompt = Prompt {
            title: tr(title).into(),
            message: tr(message).into(),
            accept: tr(accept).into(),
            action,
            parent: self.panel.panel,
            tab: self.panel.tab,
        };
        self.show(Panel::Confirm, 0, self.find(action));
    }
    pub(super) fn menu(&mut self, g: &G, b: Rect) {
        let rows = [
            (0xe8a5, "Open file…", A::Browse(Purpose::Media)),
            (0xe8b7, "Open folder…", A::Browse(Purpose::Folder)),
            (0xe968, "Open network stream…", A::Show(Panel::Network, 0)),
            (0xe958, "Open disc…", A::Show(Panel::Disc, 0)),
            (0xe714, "Capture device…", A::Show(Panel::Capture, 0)),
            (0xe8ab, "Convert…", A::Show(Panel::Convert, 0)),
            (0xe81c, "Recently opened", A::Recent),
            (0xe77b, "Profile", A::Choose(P::Profile)),
            (0xe765, "Keyboard shortcuts", A::Show(Panel::Help, 0)),
            (0xe790, "Customize player", A::Prefs(Page::Glass)),
            (0xe713, "Preferences", A::Prefs(Page::General)),
            (0xe946, "About", A::Show(Panel::About, 0)),
        ];
        g.shadow(b, 10., 1.);
        g.fill(b, 0x191919, 10., 1.);
        g.stroke(b, 0x303030, 10., 0.6);
        let start = self.begin_scroll(g, Scroll::Popup, b.pad(6.), 48. * rows.len() as f32);
        for (i, (icon, text, key)) in rows.into_iter().enumerate() {
            let row = rect(b.x + 6., start + i as f32 * 48., b.w - 12., 47.);
            let k = self.react(key, row, "");
            let label = if key == A::Choose(P::Profile) {
                format!(
                    "{} ({})",
                    tr(text),
                    option(P::Profile, self.prefs[P::Profile])
                )
            } else {
                tr(text).into()
            };
            if k > 0. {
                g.fill(row, 0x393939, 6., k)
            }
            g.glyph(
                icon,
                rect(row.x + 7., row.y, 32., row.h),
                19.,
                blend(g.theme(0xa6a6a6), g.accent, k),
                1.,
            );
            let extra = self.combo(key);
            g.text(
                &label,
                rect(
                    row.x + 46.,
                    row.y,
                    row.w - 72. - g.measure(&extra, 13.),
                    row.h,
                ),
                14.,
                blend(0xbcbcbc, 0xffffff, k),
                Left,
            );
            if matches!(key, A::Choose(_) | A::Recent) {
                g.glyph(
                    0xe76c,
                    rect(row.right() - 35., row.y, 23., row.h),
                    10.,
                    0xaaaaaa,
                    1.,
                )
            } else {
                g.text(
                    &extra,
                    rect(row.x, row.y, row.w - 14., row.h),
                    13.,
                    0x999999,
                    Right,
                )
            }
        }
        self.end_scroll(g, Scroll::Popup);
    }
    fn track_row(&mut self, g: &G, key: A, b: Rect, name: &str, on: bool) {
        let k = self.react(key, b, name);
        if k > 0. {
            g.fill(b, 0x232323, 4., k)
        }
        if on {
            g.check(rect(b.x + 6., b.y, 32., b.h), g.accent, 1.)
        }
        g.text(
            name,
            rect(b.x + 48., b.y, b.w - 61., b.h),
            14.,
            blend(if on { 0xe7e7e7 } else { 0xafafaf }, 0xffffff, k),
            Left,
        )
    }
    pub(super) fn sync_line(&mut self, g: &G, b: Rect, p: P) {
        g.text(
            tr("Delay"),
            rect(b.x, b.y, b.w - 178., b.h),
            14.,
            0xbcbcbc,
            Left,
        );
        self.glyph(
            g,
            A::Adjust(p, -50),
            rect(b.right() - 162., b.cy() - 16., 32., 32.),
            0xe738,
            "Decrease by 50 ms",
            false,
        );
        let mid = rect(b.right() - 126., b.cy() - 16., 90., 32.);
        self.hit(A::Value(p, 0), mid, "Reset delay");
        g.fill(mid, 0x090909, 4., 0.65);
        let delay = self.prefs[p];
        g.text(
            &format!("{}{delay} ms", if delay > 0 { "+" } else { "" }),
            mid,
            13.,
            0xcacaca,
            Center,
        );
        self.glyph(
            g,
            A::Adjust(p, 50),
            rect(b.right() - 32., b.cy() - 16., 32., 32.),
            0xe710,
            "Increase by 50 ms",
            false,
        )
    }
    fn track_height(&self, kind: Kind) -> f32 {
        let rows = self.state.tracks(kind);
        let compact = self.screen.h < 500.;
        let heading = if compact { 0. } else { 44. };
        let extra = match kind {
            Kind::Sub if rows.iter().any(|r| !r.external.is_empty()) => 44. + 48.,
            Kind::Sub => 88. + 48.,
            Kind::Audio => 44. + self.devices.len().max(1) as f32 * 44. + 88.,
            Kind::Video => heading + 34.,
        };
        heading + 44. * rows.len().max(1) as f32 + 21. + extra + 12.
    }
    pub(super) fn tracks(&mut self, g: &G, b: Rect, kind: Kind) {
        let (page, settings) = match kind {
            Kind::Video => (Page::Video, "Video settings"),
            Kind::Audio => (Page::Sound, "Audio settings"),
            Kind::Sub => (Page::Subs, "Subtitle settings"),
        };
        self.modal(g, b, page.title());
        let details = self.state.details.clone();
        let rows = &details.tracks[kind as usize];
        let selected = self.state.selected(kind);
        let external = kind == Kind::Sub && rows.iter().any(|r| !r.external.is_empty());
        let h = self.track_height(kind);
        let mut y = self.begin_scroll(g, Scroll::Content, rect(b.x, b.y + 56., b.w, b.h - 123.), h);
        let heading = |name: &str, y: f32| {
            g.text(
                tr(name),
                rect(b.x + 27., y, b.w - 118., 44.),
                14.,
                0x949494,
                Left,
            )
        };
        let row = |y| rect(b.x + 12., y, b.w - 26., 43.);
        let compact = self.screen.h < 500.;
        if !compact {
            heading("Tracks in this file", y);
            y += 44.;
        }
        if rows.is_empty() {
            g.text(
                tr(if self.active() {
                    "No tracks available"
                } else {
                    "No file open"
                }),
                rect(b.x + 60., y, b.w - 86., 44.),
                14.,
                0x868686,
                Left,
            );
            y += 44.
        }
        for t in rows.iter().filter(|t| !external || t.external.is_empty()) {
            self.track_row(
                g,
                A::SetTrack(kind, t.id),
                row(y),
                &t.name,
                t.id == selected,
            );
            y += 44.;
        }
        y += 12.;
        g.fill(rect(b.x + 20., y, b.w - 40., 1.), 0x232323, 0., 1.);
        y += 9.;
        let inner = |y, h| rect(b.x + 24., y, b.w - 48., h);
        match kind {
            Kind::Sub => {
                heading("External subtitles", y);
                self.glyph(
                    g,
                    A::StartMatch,
                    rect(b.right() - 98., y + 6., 32., 32.),
                    0xe70f,
                    "Match subtitles to queue",
                    false,
                );
                self.glyph(
                    g,
                    A::Browse(Purpose::Subtitle),
                    rect(b.right() - 57., y + 6., 32., 32.),
                    0xe710,
                    "Add",
                    false,
                );
                y += 44.;
                if external {
                    for t in rows.iter().filter(|t| !t.external.is_empty()) {
                        self.track_row(
                            g,
                            A::SetTrack(kind, t.id),
                            row(y),
                            &t.name,
                            t.id == selected,
                        );
                        y += 44.;
                    }
                } else {
                    self.button(
                        g,
                        A::Browse(Purpose::Subtitle),
                        inner(y + 3., 34.),
                        "Add subtitle file…",
                        false,
                    );
                    y += 44.
                }
                self.sync_line(g, inner(y + 10., 38.), P::SubDelay);
            }
            Kind::Audio => {
                heading("Output device", y);
                self.glyph(
                    g,
                    A::RefreshDevices,
                    rect(b.right() - 57., y + 6., 32., 32.),
                    0xe72c,
                    "Refresh devices",
                    false,
                );
                y += 44.;
                if self.devices.is_empty() {
                    g.text(
                        tr("System default"),
                        rect(b.x + 60., y, b.w - 75., 44.),
                        14.,
                        0x9c9c9c,
                        Left,
                    );
                    y += 44.
                }
                for i in 0..self.devices.len() {
                    let name = self.devices[i].name.clone();
                    let on = self.device == self.devices[i].id;
                    self.track_row(g, A::Output(i), row(y), &name, on);
                    y += 44.
                }
                self.button(
                    g,
                    A::Browse(Purpose::Audio),
                    inner(y + 5., 34.),
                    "Add audio file…",
                    false,
                );
                self.sync_line(g, inner(y + 50., 38.), P::AudioDelay);
            }
            Kind::Video => {
                let fit = if compact {
                    let line = inner(y, 34.);
                    g.text(tr("Video fit"), line, 13., 0x949494, Left);
                    rect(line.right() - 198., line.y, 198., line.h)
                } else {
                    heading("Video fit", y);
                    inner(y + 44., 34.)
                };
                self.drop_down(
                    g,
                    A::Choose(P::Fit),
                    fit,
                    option(P::Fit, self.prefs[P::Fit]),
                );
            }
        }
        self.end_scroll(g, Scroll::Content);
        self.button(
            g,
            A::Prefs(page),
            rect(b.x + 20., b.bottom() - 52., b.w - 40., 32.),
            settings,
            false,
        )
    }

    pub(super) fn queue_position(&self) -> f32 {
        render::lerp(
            self.panel.queue_from,
            self.panel.tab as f32,
            smooth(self.tab_motion.at(self.now)),
        )
    }

    pub(super) fn queue_panel(&mut self, g: &G, b: Rect) {
        self.tabs(
            g,
            b,
            &[
                ("Queue", 0xe90b),
                ("Bookmarks", 0xe734),
                ("Chapters", 0xe8fd),
            ],
        );
        let active = self.panel.tab;
        if !self.tab_motion.running(self.now) {
            self.queue_page(g, b, active);
            return;
        }

        // Paint only the visible pages. Keep the title, border and shadow
        // stationary and never dispatch a click to a departing page.
        let position = self.queue_position();
        let body = rect(b.x + 1., b.y + 50., b.w - 2., b.h - 51.);
        self.push_clip(g, body);
        for page in 0..self.panel.queue_scroll.len() {
            let distance = page as f32 - position;
            if distance.abs() >= 1. {
                continue;
            }
            let dx = (distance * b.w * g.dpi).round() / g.dpi;
            let area = b.offset(dx, 0.);
            let hits = self.hits.len();
            let saved = *self.scroll(Scroll::Content);
            if page != active {
                self.scroll(Scroll::Content).pos = self.panel.queue_scroll[page];
            }
            self.queue_page(g, area, page);
            if page != active {
                self.hits.truncate(hits);
                *self.scroll(Scroll::Content) = saved;
            } else {
                let scroll = self.scroll(Scroll::Content);
                scroll.area = scroll.area.intersect(body);
            }
        }
        self.pop_clip(g);
    }

    fn queue_page(&mut self, g: &G, b: Rect, page: usize) {
        let row = rect(b.x + 20., b.y + 66., b.w - 40., 34.);
        if page == 0 {
            let x = row.right() - 32.;
            let tool = |offset| rect(x - offset, row.y, 32., 32.);
            self.icon(
                g,
                A::Browse(Purpose::Enqueue),
                tool(0.),
                "add",
                "Add to queue",
                false,
            );
            self.glyph(
                g,
                A::Reset(Reset::Queue),
                tool(40.),
                0xe738,
                "Clear queue",
                false,
            );
            self.icon(
                g,
                A::Toggle(P::Shuffle),
                tool(84.),
                "shuffle",
                "Shuffle",
                self.prefs.on(P::Shuffle),
            );
            self.icon(
                g,
                A::Adjust(P::Repeat, 1),
                tool(124.),
                "repeat",
                "Repeat",
                self.prefs.on(P::Repeat),
            );
            if self.prefs[P::Repeat] == 2 {
                g.text(
                    "1",
                    rect(x - 106., row.y + 15., 14., 15.),
                    10.,
                    g.accent,
                    Center,
                )
            }
            self.glyph(
                g,
                A::Sort,
                tool(164.),
                0xe8cb,
                "Sort by name",
                self.sort_desc,
            );
            let list = rect(
                b.x + 9.,
                row.bottom() + 9.,
                b.w - 18.,
                b.bottom() - row.bottom() - 78.,
            );
            let n = self.queue.items.len();
            let start = self.begin_scroll(g, Scroll::Content, list, n as f32 * 46.);
            if n == 0 {
                g.text(
                    tr("Queue is empty"),
                    list.center(list.w, 30.).offset(0., -29.),
                    15.,
                    0x989898,
                    Center,
                );
                self.button(
                    g,
                    A::Browse(Purpose::Media),
                    list.center(173., 35.).offset(0., 22.),
                    "Open file",
                    true,
                );
            }
            for i in self.rows(Scroll::Content, 46., n) {
                let item = rect(list.x + 3., start + i as f32 * 46., list.w - 13., 45.);
                let name = self.queue.items[i].name.clone();
                let path = self.queue.items[i].path.clone();
                if self.queue.items[i].duration <= 0
                    && let Some(ms) = self.thumbnail(&path, false).map(|p| p.duration)
                    && ms > 0
                {
                    self.queue.set_duration(i, ms)
                }
                let on = self.queue.index == Some(i);
                let k = self.react(A::QueueItem(i), item, &name);
                let handle = rect(item.x + 2., item.y, 32., item.h);
                self.hit(A::Drag(i), handle, "Drag to reorder");
                if self.drag_target == Some(i) {
                    let below = matches!(self.pressed.key,A::Drag(n) if n<i);
                    g.fill(
                        rect(
                            item.x,
                            if below { item.bottom() - 1. } else { item.y },
                            item.w,
                            2.,
                        ),
                        g.accent,
                        0.,
                        1.,
                    );
                }
                let c = if on { g.accent } else { 0x929292 };
                if self.prefs.on(P::QueueNumbers) {
                    g.text(&(i + 1).to_string(), handle, 12., c, Center)
                } else if on && self.playing() {
                    g.glyph(0xe768, handle, 15., g.accent, 1.)
                } else {
                    for d in [-2., 2.] {
                        g.fill(rect(handle.cx() - 6., handle.cy() + d, 12., 1.), c, 0., 1.)
                    }
                }
                g.text(
                    &name,
                    rect(item.x + 43., item.y, item.w - 121., item.h),
                    14.,
                    if on {
                        g.accent
                    } else {
                        blend(0xbcbcbc, 0xffffff, k)
                    },
                    Left,
                );
                if item.inside(self.mouse.0, self.mouse.1) && self.drag_target.is_none() {
                    self.glyph(
                        g,
                        A::Favorite(i),
                        rect(item.right() - 68., item.y + 6., 30., 32.),
                        0xe734,
                        "Favorites",
                        self.prefs.favorites.contains(&path),
                    );
                    self.glyph(
                        g,
                        A::Remove(i),
                        rect(item.right() - 33., item.y + 6., 30., 32.),
                        0xe711,
                        "Remove from queue",
                        false,
                    )
                } else {
                    let ms = self.queue.items[i].duration;
                    g.text(
                        &if ms > 0 {
                            timestamp(ms, false)
                        } else {
                            "-".into()
                        },
                        item.pad(8.),
                        13.,
                        0x999999,
                        Right,
                    );
                }
            }
            self.end_scroll(g, Scroll::Content);
            let mut count = format!("{n}{}", tr(if n == 1 { " item" } else { " items" }));
            if n > 0 && self.queue.known == n {
                count.push_str(&format!("  ·  {}", timestamp(self.queue.total, false)))
            }
            g.text(
                &count,
                rect(row.x + 4., row.y, row.w - 203., 34.),
                13.,
                0x969696,
                Left,
            );
            g.fill(
                rect(b.x + 18., b.bottom() - 66., b.w - 36., 1.),
                0x232323,
                0.,
                1.,
            );
            self.button(
                g,
                A::Browse(Purpose::Playlist),
                rect(b.x + 19., b.bottom() - 49., 112., 32.),
                "Load",
                false,
            );
            self.button(
                g,
                if n > 0 {
                    A::Browse(Purpose::SavePlaylist)
                } else {
                    A::None
                },
                rect(b.x + 141., b.bottom() - 49., b.w - 160., 32.),
                "Save playlist…",
                false,
            );
        } else {
            let marks = page == 1;
            if marks {
                self.edit_field(
                    g,
                    Field::MarkName,
                    rect(row.x, row.y, row.w - 48., 34.),
                    "Bookmark name",
                    false,
                );
                self.glyph(
                    g,
                    A::AddMark,
                    rect(row.right() - 36., row.y, 36., 34.),
                    0xe710,
                    "Add bookmark",
                    false,
                );
            }
            let start = if marks { row.bottom() + 16. } else { row.y };
            let list = rect(
                b.x + 14.,
                start,
                b.w - 28.,
                b.bottom() - start - if marks { 54. } else { 20. },
            );
            let n = if marks {
                self.queue.current().map_or(0, |f| f.marks.len())
            } else {
                self.state.details.chapters.len()
            };
            let y = self.begin_scroll(g, Scroll::Content, list, n as f32 * 46.);
            if n == 0 {
                g.text(
                    tr(if marks {
                        "No bookmarks in this session"
                    } else {
                        "No chapters in this file"
                    }),
                    list,
                    14.,
                    0x888888,
                    Center,
                )
            }
            for i in self.rows(Scroll::Content, 46., n) {
                let (time, name) = if marks {
                    self.queue.current().unwrap().marks[i].clone()
                } else {
                    self.state.details.chapters[i].clone()
                };
                let item = rect(list.x, y + i as f32 * 46., list.w - 8., 43.);
                let k = self.react(if marks { A::Mark(i) } else { A::Chapter(i) }, item, &name);
                if k > 0. {
                    g.fill(item, 0x262626, 5., k)
                }
                let c = if !marks && self.state.chapter == i as i32 {
                    g.accent
                } else {
                    0xcacaca
                };
                g.text(
                    &name,
                    rect(item.x + 9., item.y, item.w - 127., item.h),
                    14.,
                    c,
                    Left,
                );
                if time >= 0 {
                    g.text(
                        &timestamp(time, false),
                        rect(item.right() - 116., item.y, 72., item.h),
                        13.,
                        0x999999,
                        Right,
                    )
                }
                if marks {
                    self.glyph(
                        g,
                        A::RemoveMark(i),
                        rect(item.right() - 36., item.y + 6., 30., 30.),
                        0xe711,
                        "Remove",
                        false,
                    )
                }
            }
            self.end_scroll(g, Scroll::Content);
            if marks && n > 0 {
                self.button(
                    g,
                    A::Reset(Reset::Marks),
                    rect(b.x + 18., b.bottom() - 48., b.w - 36., 32.),
                    "Clear bookmarks",
                    false,
                )
            }
        }
    }
}
