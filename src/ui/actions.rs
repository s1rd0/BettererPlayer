use super::*;
use super::{
    dialogs::FORMATS,
    preferences::{option, options},
};

impl App {
    fn preset(&mut self, index: usize) {
        let Some(preset) = self.engine.presets.get(index) else {
            return;
        };
        self.prefs.set(P::EqGain, preset.preamp);
        self.prefs.eq = preset.bands;
        self.eq_preset = Some(index);
        self.prefs.set(P::EqOn, 1);
        self.configure(P::EqOn);
        self.change();
    }
    fn profile(&mut self, id: i32) {
        self.prefs.set(P::Speed, 100);
        self.prefs.set(P::Fit, 0);
        self.prefs.set(P::Repeat, i32::from(id == 2));
        self.prefs.set(P::StopLast, i32::from(id == 0 || id == 3));
        self.prefs.set(
            P::Skip,
            match id {
                2 => 5,
                3 => 3,
                _ => 10,
            },
        );
        self.prefs.set(P::AlwaysTop, i32::from(id == 3));
        self.prefs.set(P::IdleBars, i32::from(id == 0));
        self.prefs.set(P::PauseMin, i32::from(id != 2));
        self.prefs.set(P::EqOn, 0);
        if id == 2 {
            self.preset(1)
        }
        self.configure(P::Speed);
        self.configure(P::EqOn);
        self.ops.push(WindowOp::Top(id == 3));
        self.osd(format!(
            "{}{}",
            tr("Profile   ·   "),
            option(P::Profile, id)
        ));
    }
    pub(super) fn setting(&mut self, p: P, value: i32) {
        let last = self.prefs[p];
        self.prefs.set(p, value);
        let value = self.prefs[p];
        if p.range() == (0, 1) && last != value {
            let time = self.ms(190.);
            let motion = &mut self.toggles[p as usize];
            if !motion.running(self.now) {
                motion.direct(last as f32)
            }
            motion.toward(value as f32, self.now, time);
        }
        match p {
            P::Language => {
                settings::language(value);
                self.engine.send(Command::Refresh)
            }
            P::Profile => self.profile(value),
            P::Volume => self.volume(value, false),
            P::Boost if value == 0 && self.prefs[P::Volume] > 100 => self.volume(100, false),
            P::Mute => {
                self.configure(p);
                self.osd(tr(if value != 0 { "Muted" } else { "Sound on" }))
            }
            P::Speed
            | P::SubDelay
            | P::AudioDelay
            | P::SoundChannel
            | P::EqOn
            | P::EqGain
            | P::Bright
            | P::ContrastVideo
            | P::Saturation
            | P::Gamma
            | P::Deinterlace => self.configure(p),
            P::AlwaysTop => self.ops.push(WindowOp::Top(value != 0)),
            P::UiScale => self.ops.push(WindowOp::Redraw),
            P::SubEnabled => {
                if value != 0 && self.prefs.on(P::HwDecode) && self.active() {
                    self.reload();
                }
                self.configure(p)
            }
            P::SubFolders if self.side.open => self.load_nav(),
            P::SubAuto
            | P::SubLang
            | P::AudioLang
            | P::HwDecode
            | P::DropLate
            | P::SubSize
            | P::SubColor
            | P::SubEncoding
            | P::SubOutline
            | P::SubBold
            | P::SubOpacity
            | P::SubBack
            | P::SubPosition
                if self.active() && self.pressed.key == A::None =>
            {
                self.osd(tr("This setting will apply when you open a file."))
            }
            P::Shuffle => self.queue.reset_shuffle(),
            P::Motion if !self.motion() => {
                self.panel.motion.direct(1.);
                self.tab_motion.direct(1.);
                self.view_motion.direct(1.);
                self.test_motion.direct(1.);
                self.side
                    .motion
                    .direct(if self.side.open { 1. } else { 0. });
            }
            P::Recent | P::Resume | P::RestoreQueue | P::HistorySize => {
                self.prefs.normalize();
                if self.side.nav == Nav::Recent && self.side.open {
                    self.load_nav()
                }
            }
            _ => {}
        }
        self.change();
    }
    fn reset(&mut self, what: Reset, confirmed: bool) {
        if !confirmed {
            let confirm = match what {
                Reset::All => Some((
                    "Default settings",
                    "Restore the default settings?",
                    "Restore",
                )),
                Reset::Queue => Some(("Queue", "Clear the queue?", "Clear")),
                Reset::Keys => Some((
                    "Keyboard shortcuts",
                    "Restore the default shortcuts?",
                    "Restore",
                )),
                Reset::History => Some((
                    "Privacy",
                    "Clear history and saved playback positions?",
                    "Clear",
                )),
                Reset::Favorites => Some(("Favorites", "Clear all favorites?", "Clear")),
                Reset::Marks => Some(("Bookmarks", "Clear bookmarks?", "Clear")),
                _ => None,
            };
            if let Some((title, body, ok)) = confirm {
                self.confirm(title, body, ok, A::Reset(what));
                return;
            }
        }
        let fields: &[P] = match what {
            Reset::Appearance => &[
                P::Motion,
                P::Sheen,
                P::GlassPower,
                P::MotionTime,
                P::Accent,
                P::Contrast,
                P::Theme,
                P::UiScale,
            ],
            Reset::Audio => {
                self.prefs.eq = [0; 10];
                self.eq_preset = None;
                &[
                    P::EqOn,
                    P::EqGain,
                    P::AudioLang,
                    P::SoundChannel,
                    P::AudioDelay,
                    P::StartVolume,
                    P::Boost,
                    P::RememberVolume,
                ]
            }
            Reset::Video => &[
                P::Fit,
                P::Rotate,
                P::Flip,
                P::Zoom,
                P::Bright,
                P::ContrastVideo,
                P::Saturation,
                P::Gamma,
                P::Deinterlace,
            ],
            Reset::Subs => &[
                P::SubSize,
                P::SubBold,
                P::SubBack,
                P::SubColor,
                P::SubOpacity,
                P::SubOutline,
                P::SubPosition,
            ],
            Reset::All => {
                self.prefs.reset();
                settings::language(self.prefs[P::Language]);
                self.eq_preset = None;
                self.queue.reset_shuffle();
                for k in [
                    P::Speed,
                    P::Mute,
                    P::SubDelay,
                    P::AudioDelay,
                    P::SoundChannel,
                    P::EqOn,
                    P::Bright,
                    P::Deinterlace,
                ] {
                    self.configure(k)
                }
                self.ops.extend([WindowOp::Top(false), WindowOp::Redraw]);
                &[]
            }
            Reset::Keys => {
                self.keys = keys::KEYS.iter().map(|k| k.2).collect();
                self.keys_dirty = true;
                &[]
            }
            Reset::Queue => {
                self.stop();
                self.queue.clear();
                self.thumbs.cancel();
                self.cache.clear();
                &[]
            }
            Reset::History => {
                self.prefs.recent.clear();
                self.prefs.resume.clear();
                &[]
            }
            Reset::Favorites => {
                self.prefs.favorites.clear();
                &[]
            }
            Reset::Marks => {
                if let Some(row) = self.queue.current_mut() {
                    row.marks.clear()
                }
                &[]
            }
        };
        for &key in fields {
            self.setting(key, key.spec().1)
        }
        if self.side.open {
            self.load_nav()
        }
        self.change()
    }
    fn shortcut(&mut self, k: Shortcut) {
        use Shortcut::*;
        match k {
            ShowTime => self.osd(format!(
                "{}   /   {}",
                timestamp(self.display_time, true),
                timestamp(self.state.length, true)
            )),
            ToggleControls => {
                self.force_bars = !self.force_bars;
                self.last_activity = self.now
            }
            FrameStep => self.engine.send(Command::Step),
            TrackAudio => self.cycle(Kind::Audio, false),
            TrackSub => self.cycle(Kind::Sub, false),
            SubOff => self.cycle(Kind::Sub, true),
            Louder | Quieter => self.volume(
                self.prefs[P::Volume]
                    + if k == Louder { 1 } else { -1 } * self.prefs[P::VolumeStep],
                true,
            ),
            Slower | Faster | NormalSpeed => {
                let speed = match k {
                    Slower => self.prefs[P::Speed] - 10,
                    Faster => self.prefs[P::Speed] + 10,
                    _ => 100,
                };
                self.setting(P::Speed, speed);
                self.osd(format!("{:.2}×", self.prefs[P::Speed] as f32 / 100.));
            }
            AdvanceSub | DelaySub | AdvanceAudio | DelayAudio => {
                let p = if matches!(k, AdvanceSub | DelaySub) {
                    P::SubDelay
                } else {
                    P::AudioDelay
                };
                self.setting(
                    p,
                    self.prefs[p]
                        + if matches!(k, AdvanceSub | AdvanceAudio) {
                            -50
                        } else {
                            50
                        },
                );
                self.osd(format!(
                    "{}   {:+} ms",
                    tr(if p == P::SubDelay {
                        "Subtitle delay"
                    } else {
                        "Audio delay"
                    }),
                    self.prefs[p]
                ));
            }
            JumpBack | JumpForward | BackSmall | ForwardSmall | BackLarge | ForwardLarge => {
                let seconds = match k {
                    BackSmall | ForwardSmall => 3,
                    BackLarge | ForwardLarge => 60,
                    _ => self.prefs[P::Skip],
                };
                let step = if matches!(k, BackSmall | BackLarge | JumpBack) {
                    -1
                } else {
                    1
                };
                self.seek(self.display_time + i64::from(seconds * step) * 1000);
                self.osd(timestamp(self.display_time, true));
            }
        }
    }
    fn add_mark(&mut self) {
        if self.state.length <= 0 {
            return;
        }
        let mut name = self.value(Field::MarkName).trim().to_string();
        let Some(row) = self.queue.current_mut() else {
            return;
        };
        if name.is_empty() {
            name = format!("{}{}", tr("Bookmark "), row.marks.len() + 1)
        }
        row.marks.push((self.display_time, name));
        row.marks.sort_by_key(|r| r.0);
        self.edit(Field::MarkName).assign("", false);
        self.osd(tr("Bookmark added"));
    }
    fn open_stream(&mut self) {
        if !self.prefs.on(P::AllowNetwork) {
            self.notify(tr("Enable network streams in Preferences."));
            return;
        }
        let links = self
            .value(Field::Url)
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect::<Vec<_>>();
        if links.is_empty() || links.iter().any(|p| !files::stream_url(p)) {
            self.notify(tr("Check the stream address."));
            return;
        }
        self.side.streams.clone_from(&links);
        self.hide(true);
        self.enqueue(links, false, true);
        let title = self.value(Field::StreamTitle).trim().to_owned();
        if !title.is_empty()
            && let Some(item) = self.queue.current_mut()
        {
            item.name = title
        }
        if self.side.open && self.side.nav == Nav::Streams {
            self.load_nav()
        }
    }
    fn create_playlist(&mut self) {
        let name = self.value(Field::PlaylistName).trim();
        if name.is_empty()
            || name.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*', '\r', '\n'])
            || name.len() > 160
        {
            self.notify(tr("Enter a valid playlist name."));
            return;
        }
        if self.playlist.is_empty() {
            self.notify(tr("Add at least one file."));
            return;
        }
        let dir = self.prefs.dir.join("Playlists");
        if std::fs::create_dir_all(&dir).is_err()
            || files::save(&dir.join(format!("{name}.m3u8")), &self.playlist, false).is_err()
        {
            self.notify(tr("Could not save the playlist. Try another name."));
            return;
        }
        self.hide(true);
        if !self.side.open {
            self.toggle_side(true)
        }
        self.navigate(Nav::Lists, true);
        self.notify(tr("Playlist saved."));
    }
    pub(super) fn side_options(&mut self, index: usize, b: Rect) {
        let mut options = vec![];
        if index == usize::MAX {
            for (name, key) in [
                ("Open file…", A::Browse(Purpose::Media)),
                ("Add to queue…", A::Browse(Purpose::Enqueue)),
                ("Create playlist…", A::Show(Panel::Playlist, 0)),
                ("Load playlist…", A::Browse(Purpose::Playlist)),
                ("Open stream…", A::Show(Panel::Network, 0)),
            ] {
                options.push((tr(name).to_owned(), key, false))
            }
            if matches!(self.side.nav, Nav::Videos | Nav::Music) {
                options.push((
                    tr("Choose folder…").into(),
                    A::Browse(Purpose::Library),
                    false,
                ))
            }
        } else if let Some(file) = self.side.files.get(index) {
            options.push((tr("Play").into(), A::SideItem(index), false));
            options.push((tr("Add to queue").into(), A::Enqueue(index), false));
            if !is_url(file) && self.side.nav != Nav::Lists {
                options.push((
                    tr("Favorites").into(),
                    A::SideRemove(index),
                    self.prefs.favorites.contains(file),
                ))
            }
        }
        self.choose(b, options, false)
    }
    fn library_item(&mut self, i: usize, append: bool) {
        let Some(file) = self.side.files.get(i).cloned() else {
            return;
        };
        if self.side.nav == Nav::Lists {
            if let Ok(mut paths) = files::import(Path::new(&file)) {
                paths.retain(|p| !is_url(p) || self.prefs.on(P::AllowNetwork));
                self.enqueue(paths, append, !append)
            } else {
                self.notify(tr("Could not load the file."))
            }
        } else if append {
            self.enqueue(vec![file], true, false)
        } else if let Some(index) = self.queue.items.iter().position(|item| item.path == file) {
            if self.queue.index == Some(index) && self.active() {
                self.toggle_play()
            } else {
                self.play_at(index, None)
            }
        } else {
            self.enqueue(vec![file], true, true)
        }
    }

    pub(super) fn action(&mut self, g: &G, key: A, b: Rect) {
        self.dirty = true;
        self.last_activity = self.now;
        if !self.choice.options.is_empty() && !matches!(key, A::Scroll(_)) {
            self.choice = Choice::default()
        }
        match key {
            A::None
            | A::Block
            | A::Video
            | A::Seek
            | A::MiniSeek
            | A::Volume
            | A::Scroll(_)
            | A::Slider(..)
            | A::EqBand(_)
            | A::Drag(_) => {}
            A::Window(op) => self.ops.push(op),
            A::Shortcut(k) => self.shortcut(k),
            A::Show(p, tab) => {
                if self.panel.panel == p
                    && !self.panel.closing
                    && matches!(p, Panel::Menu | Panel::Quick | Panel::Tracks | Panel::Queue)
                {
                    if p == Panel::Tracks && tab != self.panel.tab {
                        self.set_tab(tab, b)
                    } else {
                        self.hide(false)
                    }
                } else {
                    if p == Panel::Playlist {
                        self.playlist = self.queue.paths();
                        self.edit(Field::PlaylistName).assign("", false)
                    }
                    self.show(p, tab, b)
                }
            }
            A::Close | A::Skip => self.hide(false),
            A::Back => self.back(),
            A::Sidebar => self.toggle_side(!self.side.open),
            A::Prev => self.advance(true, false),
            A::Play => self.toggle_play(),
            A::Stop | A::MiniClose => self.stop(),
            A::Next => self.advance(false, false),
            A::Mute => self.setting(P::Mute, 1 - self.prefs[P::Mute]),
            A::Tab(tab) => self.set_tab(tab, b),
            A::Toggle(p) => self.setting(p, 1 - self.prefs[p]),
            A::Adjust(p, n) => {
                let mut value = self.prefs[p] + n;
                if p == P::Repeat {
                    value = value.rem_euclid(3)
                }
                self.setting(p, value);
                if p == P::Repeat {
                    self.osd(option(p, value))
                }
            }
            A::Value(p, v) => self.setting(p, v),
            A::Choose(p) => {
                let rows = options(p)
                    .iter()
                    .enumerate()
                    .map(|(i, &s)| {
                        (
                            tr(s).to_string(),
                            A::Value(p, i as i32),
                            self.prefs[p] == i as i32,
                        )
                    })
                    .collect();
                self.choose(b, rows, self.panel.panel == Panel::Menu)
            }
            A::Prefs(page) => {
                if self.panel.panel == Panel::Prefs {
                    self.edit(Field::PrefSearch).assign("", false);
                    self.set_tab(page as usize, b);
                    self.scroll(Scroll::Content).pos = 0.;
                } else {
                    self.show(Panel::Prefs, page as usize, b)
                }
            }
            A::Edit(field) => {
                self.focus_edit(field);
                if field == Field::Path {
                    let edit = self.edit(field);
                    edit.assign(edit.text.clone(), true)
                }
            }
            A::Clear(field) => {
                self.edit(field).assign("", false);
                self.focus_edit(field);
                self.edited(field)
            }
            A::Browse(p) => {
                if p == Purpose::Library {
                    self.browser.root = usize::from(self.side.nav == Nav::Music)
                }
                self.browse(p, b)
            }
            A::Parent => self.go_folder(
                self.browser
                    .directory
                    .parent()
                    .map(Path::to_owned)
                    .unwrap_or_default(),
                true,
            ),
            A::Dir(d) => {
                if let Some(i) = self.browser.point.checked_add_signed(d as isize)
                    && let Some(path) = self.browser.history.get(i).cloned()
                {
                    self.browser.point = i;
                    self.go_folder(path, false)
                }
            }
            A::Place(i) => {
                if let Some(row) = self.browser.places.get(i) {
                    self.go_folder(row.1.clone(), true)
                }
            }
            A::Crumb(i) => {
                if let Some(row) = self.browser.trail.get(i) {
                    self.go_folder(row.1.clone(), true)
                }
            }
            A::File(i) => self.select_file(g, i, self.held_mods, false),
            A::Accept => self.accept(g),
            A::AllFiles => {
                self.browser.all = !self.browser.all;
                self.go_folder(self.browser.directory.clone(), false)
            }
            A::SetRoot(index) => {
                self.browser.root = index;
                self.browse(Purpose::MediaRoot, b)
            }
            A::Stream => self.open_stream(),
            A::DiscMode(i) => self.disc = i,
            A::DiscDrive(i) => {
                if i < self.optical.len() {
                    self.drive = i
                } else {
                    self.choose(
                        b,
                        self.optical
                            .iter()
                            .enumerate()
                            .map(|(i, p)| {
                                (p.display().to_string(), A::DiscDrive(i), self.drive == i)
                            })
                            .collect(),
                        false,
                    )
                }
            }
            A::DiscStart => {
                if let Some(path) = self.optical.get(self.drive) {
                    let url = format!(
                        "{}:///{}",
                        ["dvd", "bluray", "cdda"][self.disc],
                        path.display().to_string().replace('\\', "/")
                    );
                    self.hide(true);
                    self.enqueue(vec![url], false, true)
                }
            }
            A::Recent => {
                let mut rows: Vec<_> = self
                    .prefs
                    .recent
                    .iter()
                    .enumerate()
                    .map(|(i, p)| (display_name(p), A::OpenRecent(i), false))
                    .collect();
                if rows.is_empty() {
                    rows.push((tr("Privacy").into(), A::Prefs(Page::Privacy), false))
                }
                self.choose(b, rows, true)
            }
            A::OpenRecent(i) => {
                if let Some(path) = self.prefs.recent.get(i).cloned() {
                    self.hide(true);
                    self.enqueue(vec![path], false, true)
                }
            }
            A::Welcome(i) => self.set_tab(i, b),
            A::TestGlass => {
                self.test_origin = b;
                self.test_motion.open(self.now, self.ms(600.))
            }
            A::SetTrack(k, id) => self.set_track(k, id),
            A::Output(i) => {
                if let Some(device) = self.devices.get(i) {
                    self.device.clone_from(&device.id);
                    self.engine.send(Command::Device(self.device.clone()))
                }
            }
            A::RefreshDevices => self.engine.send(Command::Devices),
            A::QueueItem(i) => {
                if self.queue.index == Some(i) && self.active() {
                    self.toggle_play()
                } else {
                    self.play_at(i, None)
                }
            }
            A::Remove(i) => self.remove(i),
            A::Sort => {
                self.queue.sort(self.sort_desc);
                self.sort_desc = !self.sort_desc;
                self.change()
            }
            A::Mark(i) => {
                if let Some(&(time, _)) = self.queue.current().and_then(|row| row.marks.get(i)) {
                    self.seek(time)
                }
            }
            A::AddMark => self.add_mark(),
            A::RemoveMark(i) => {
                if let Some(item) = self.queue.current_mut()
                    && i < item.marks.len()
                {
                    item.marks.remove(i);
                }
            }
            A::Chapter(i) => self.engine.send(Command::Chapter(i as i32)),
            A::Favorite(i) => {
                if let Some(row) = self.queue.items.get(i) {
                    self.favorite(row.path.clone())
                }
            }
            A::SideNav(nav) => self.navigate(nav, true),
            A::SideItem(i) => self.library_item(i, false),
            A::SideRemove(i) => {
                if let Some(path) = self.side.files.get(i) {
                    self.favorite(path.clone())
                }
            }
            A::SideMore(i) => self.side_options(i, b),
            A::SideAdd => match self.side.nav {
                Nav::Lists => self.action(g, A::Show(Panel::Playlist, 0), b),
                Nav::Streams => self.show(Panel::Network, 0, b),
                Nav::Videos | Nav::Music => self.action(g, A::Browse(Purpose::Library), b),
                Nav::Recent => self.show(Panel::Prefs, Page::Privacy as usize, b),
                Nav::Home => self.browse(Purpose::Media, b),
            },
            A::SideExpand => {
                self.side_transition(b, true);
                self.side.expanded = !self.side.expanded;
                self.scroll(Scroll::Side).pos = 0.;
            }
            A::SideHistory(d) => {
                if let Some(i) = self.side.point.checked_add_signed(d as isize)
                    && let Some(&nav) = self.side.history.get(i)
                {
                    self.side.point = i;
                    self.navigate(nav, false)
                }
            }
            A::SideView => {
                self.side_transition(b, false);
                self.side.grid = !self.side.grid;
                self.scroll(Scroll::Side).pos = 0.;
            }
            A::SideSort => {
                self.side.desc = !self.side.desc;
                self.filter_side()
            }
            A::SideSearch => {
                self.side.search = true;
                self.focus_edit(Field::SideSearch)
            }
            A::Enqueue(i) => self.library_item(i, true),
            A::Confirm => {
                let action = self.prompt.action;
                let (p, tab) = (self.prompt.parent, self.prompt.tab);
                self.show(p, tab, self.panel.anchor);
                match action {
                    A::Reset(which) => self.reset(which, true),
                    A::Accept => self.accept(g),
                    _ => {}
                }
            }
            A::Reset(which) => self.reset(which, false),
            A::Snapshot => {
                if g.frame.is_some() {
                    self.browse(Purpose::SaveSnapshot, b)
                } else {
                    self.notify(tr("No frame to save."))
                }
            }
            A::Preset => self.choose(
                b,
                self.engine
                    .presets
                    .iter()
                    .enumerate()
                    .map(|(i, row)| {
                        (
                            row.name.clone(),
                            A::ChoosePreset(i),
                            self.eq_preset == Some(i),
                        )
                    })
                    .collect(),
                false,
            ),
            A::ChoosePreset(index) => self.preset(index),
            A::JumpTo => {
                if let Some(ms) = parse_time(self.value(Field::Jump)) {
                    self.seek(ms);
                    self.hide(false)
                } else {
                    self.notify(tr("Enter the time as 00:00:00."))
                }
            }
            A::Format(n) => {
                if n == 255 {
                    self.choose(
                        b,
                        FORMATS
                            .into_iter()
                            .enumerate()
                            .map(|(i, s)| {
                                (
                                    s.to_string(),
                                    A::Format(i as u8),
                                    self.conversion.format == i as u8,
                                )
                            })
                            .collect(),
                        false,
                    )
                } else {
                    self.conversion.format = n;
                    if !self.conversion.output.as_os_str().is_empty() {
                        self.conversion
                            .output
                            .set_extension(self.export_extension());
                    }
                }
            }
            A::Export => {
                if self.conversion.active.is_none() {
                    match self.engine.convert(
                        &self.conversion.source,
                        &self.conversion.output,
                        self.conversion.format,
                    ) {
                        Ok(job) => {
                            self.conversion.active = Some(job);
                            self.conversion.status.clear();
                            self.osd(tr("Conversion started."))
                        }
                        Err(e) => self.notify(e.to_string()),
                    }
                }
            }
            A::CancelExport => self.conversion.active = None,
            A::CaptureStart => {
                self.hide(true);
                self.enqueue(vec!["dshow://".into()], false, true);
                if let Some(item) = self.queue.current_mut() {
                    item.name = tr("Camera preview").into()
                }
            }
            A::CreatePlaylist => self.create_playlist(),
            A::RemovePlaylist(i) => {
                if i < self.playlist.len() {
                    self.playlist.remove(i);
                }
            }
            A::EditKey(i) => {
                self.recording = Some(i);
                self.field = Field::None
            }
            A::Reload => self.reload(),
            A::StartMatch => self.browse(Purpose::SubFolder, b),
            A::ApproveMatch => {
                let count = self.transfer.matches.iter().filter(|x| x.2).count();
                for (i, path, on) in std::mem::take(&mut self.transfer.matches) {
                    if !on {
                        continue;
                    }
                    if Some(i) == self.queue.index && self.active() {
                        self.attach(path, Kind::Sub)
                    } else if let Some(item) = self.queue.items.get_mut(i)
                        && !item.subtitles.contains(&path)
                    {
                        item.subtitles.push(path)
                    }
                }
                self.hide(false);
                self.notify(format!("{}{count}", tr("Matched files   ·   ")))
            }
            A::Match(i) => {
                if let Some(row) = self.transfer.matches.get_mut(i) {
                    row.2 = !row.2
                }
            }
            A::IntervalA => {
                self.loop_a = Some(self.display_time);
                self.loop_b = None;
                self.osd(format!("A   {}", timestamp(self.display_time, true)))
            }
            A::IntervalB => {
                if let Some(a) = self.loop_a
                    && self.display_time > a
                {
                    self.loop_b = Some(self.display_time);
                    self.seek(a);
                    self.osd("A-B")
                }
            }
            A::IntervalClear => {
                self.loop_a = None;
                self.loop_b = None;
            }
            A::ChooseSleep => {
                let mut options = vec![(tr("Off").into(), A::SetSleep(0), self.sleep_until <= 0.)];
                options.extend(
                    [5, 10, 15, 20, 30, 45, 60, 90, 120]
                        .map(|n| (format!("{n} min"), A::SetSleep(n), false)),
                );
                self.choose(b, options, false)
            }
            A::SetSleep(n) => {
                self.sleep_until = if n > 0 {
                    self.now + n as f64 * 60000.
                } else {
                    0.
                }
            }
            A::Navigate(n) => self.engine.send(Command::Navigate(n)),
            A::Title(i) => self.engine.send(Command::Title(i)),
        }
    }
}
