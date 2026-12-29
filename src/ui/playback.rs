use super::*;
impl App {
    pub(super) fn remember(&mut self) {
        if !self.prefs.on(P::Resume) || !self.ready {
            return;
        }
        let Some(item) = self.queue.current() else {
            return;
        };
        if is_url(&item.path) {
            return;
        }
        let key = item.path.to_lowercase();
        let time = self.state.position;
        if time >= 5000 && self.state.length > time + 8000 {
            self.prefs.resume.insert(key, time);
        } else {
            self.prefs.resume.remove(&key);
        }
        while self.prefs.resume.len() > 500 {
            self.prefs.resume.pop_first();
        }
        self.change()
    }
    fn clear_frame(&mut self) {
        self.preview = None;
        self.hover_ms = -1;
        self.requested = -1;
        self.reset_frame = true;
        self.ready = false;
        self.generated = 0;
        self.loop_a = None;
        self.loop_b = None;
        self.display_time = 0;
        self.pending_until = 0.;
        self.force_bars = false;
        self.state = State::default();
        self.minimized_pause = false;
        self.dirty = true;
    }
    pub(super) fn stop(&mut self) {
        self.remember();
        self.engine.stop();
        self.clear_frame();
    }
    pub(super) fn play_at(&mut self, index: usize, resume: Option<(i64, bool)>) {
        if index >= self.queue.items.len() {
            return;
        }
        let selected = self.state.selected;
        if resume.is_none() {
            self.remember()
        }
        self.clear_frame();
        self.queue.index = Some(index);
        let item = &self.queue.items[index];
        let mut source = Source::file(&item.path);
        source.audio.clone_from(&item.audio);
        source.subtitles.clone_from(&item.subtitles);
        if let Some((ms, paused)) = resume {
            source.time = ms;
            source.paused = paused;
            source.selection = selected.map(|id| (id >= 0).then_some(id));
        } else if self.prefs.on(P::Resume) && !is_url(&item.path) {
            source.time = self
                .prefs
                .resume
                .get(&item.path.to_lowercase())
                .copied()
                .unwrap_or(0);
        }
        if item.path == "dshow://" {
            source.camera = Some((
                self.value(Field::CaptureDevice).trim().into(),
                self.value(Field::CaptureMic).trim().into(),
            ));
        }
        if let Err(e) = self.engine.open(source, &self.prefs) {
            self.engine.stop();
            self.state.status = Status::Error;
            self.state.error = e.to_string();
            self.notify(e.to_string());
            return;
        }
        self.state = self.engine.state();
        self.generated = self.state.generation;
        self.last_activity = self.now;
        if self.prefs.on(P::FullStart) && !self.full && !self.mini && !self.testing {
            self.ops.push(WindowOp::Fullscreen)
        }
        if self.panel.panel == Panel::Queue && self.panel.tab == 0 {
            self.scroll(Scroll::Content).reveal(index as f32 * 46., 46.)
        }
        self.change();
    }
    pub(super) fn retry_video(&mut self) {
        self.engine.gpu_available = false;
        if let Some(index) = self.queue.index {
            self.play_at(
                index,
                Some((self.display_time, self.state.status == Status::Paused)),
            );
            self.notify(tr("Switched to compatibility mode."));
        }
    }
    pub(super) fn reload(&mut self) {
        if let Some(index) = self.queue.index
            && self.active()
            && self.queue.items[index].path != "dshow://"
        {
            self.play_at(
                index,
                Some((self.display_time, self.state.status == Status::Paused)),
            );
            self.osd(tr("Playback settings applied"));
        }
    }
    pub fn pause(&mut self, pause: bool) {
        if self.active() {
            self.engine.send(Command::Pause(pause));
            self.dirty = true
        }
    }
    pub(super) fn toggle_play(&mut self) {
        if self.active() {
            self.pause(self.playing());
        } else if !self.queue.items.is_empty() {
            self.play_at(self.queue.index.unwrap_or(0), None);
        } else {
            self.browse(Purpose::Media, Rect::default())
        }
    }
    pub(super) fn advance(&mut self, back: bool, automatic: bool) {
        if let Some(i) = self.queue.next(back, automatic, &self.prefs) {
            self.play_at(i, None);
        } else if automatic {
            self.stop()
        }
    }
    pub(super) fn seek(&mut self, ms: i64) {
        if !self.active() || !self.state.seekable || self.state.length <= 0 {
            return;
        }
        self.display_time = ms.clamp(0, self.state.length - 1);
        self.pending_until = self.now + 1100.;
        self.engine.send(Command::Seek(self.display_time));
        self.dirty = true;
    }
    pub(super) fn volume(&mut self, v: i32, osd: bool) {
        self.prefs.set(
            P::Volume,
            v.clamp(0, if self.prefs.on(P::Boost) { 200 } else { 100 }),
        );
        self.prefs.set(P::Mute, 0);
        self.configure(P::Volume);
        self.change();
        if osd {
            self.osd(format!("{}   {} %", tr("Volume"), self.prefs[P::Volume]))
        }
    }
    pub(super) fn configure(&self, p: P) {
        self.engine
            .send(Command::Configure(self.prefs.playback(), p))
    }
    pub(super) fn set_track(&mut self, k: Kind, id: i32) {
        if !self.active() {
            return;
        }
        if k == Kind::Sub {
            let restart = !self.engine.output.direct()
                && self.prefs.on(P::HwDecode)
                && !self.prefs.on(P::SubEnabled)
                && id >= 0;
            self.prefs.set(P::SubEnabled, i32::from(id >= 0));
            self.state.selected[0] = id;
            if restart {
                self.reload();
            }
            self.change();
        }
        self.engine.send(Command::Select(k, id));
        self.state.selected[k as usize] = id;
        self.dirty = true;
    }
    pub(super) fn cycle(&mut self, k: Kind, toggle: bool) {
        let selected = self.state.selected(k);
        let ids = self
            .state
            .tracks(k)
            .iter()
            .filter(|t| t.id >= 0)
            .map(|t| t.id)
            .collect::<Vec<_>>();
        if ids.is_empty() {
            self.notify(tr("No tracks available"));
            return;
        }
        let id = if toggle && selected >= 0 {
            -1
        } else {
            ids[ids
                .iter()
                .position(|&n| n == selected)
                .map_or(0, |i| (i + 1) % ids.len())]
        };
        self.set_track(k, id);
        if let Some(row) = self.state.tracks(k).iter().find(|r| r.id == id) {
            self.osd(row.name.clone())
        }
    }
    pub(super) fn attach(&mut self, file: String, k: Kind) {
        if !self.active() {
            self.notify(tr("Open a video first."));
            return;
        }
        let Some(item) = self.queue.current_mut() else {
            return;
        };
        let list = if k == Kind::Sub {
            &mut item.subtitles
        } else {
            &mut item.audio
        };
        if !list.contains(&file) {
            list.push(file.clone())
        }
        if k == Kind::Sub && !self.prefs.on(P::SubEnabled) {
            self.prefs.set(P::SubEnabled, 1);
            if self.prefs.on(P::HwDecode) && !self.engine.output.direct() {
                self.reload();
                return;
            }
        }
        self.engine.send(Command::Attach(k, file));
        self.change();
    }
    pub fn open_files(&mut self, paths: Vec<String>, append: bool) {
        let mut list = vec![];
        let mut subs = vec![];
        let single = paths.len() == 1;
        for raw in paths {
            let path = raw.trim().trim_matches('"');
            if path.is_empty() {
                continue;
            }
            if is_url(path) {
                if files::disc_url(path)
                    || self.prefs.on(P::AllowNetwork) && files::stream_url(path)
                {
                    list.push(path.to_string())
                }
                continue;
            }
            let Ok(path) = std::path::absolute(path) else {
                continue;
            };
            if path.is_dir() {
                if single {
                    self.read_folder(
                        path,
                        if append {
                            Purpose::Enqueue
                        } else {
                            Purpose::Folder
                        },
                    );
                    return;
                }
                let rows = Listing {
                    dir: path,
                    media_only: true,
                    ..Listing::default()
                }
                .read(&|| false);
                list.extend(rows.files.into_iter().map(|r| r.path));
                continue;
            }
            match files::kind(&path) {
                FileType::Subtitle => subs.push(path.display().to_string()),
                FileType::Playlist => {
                    if let Ok(rows) = files::import(&path) {
                        list.extend(
                            rows.into_iter()
                                .filter(|p| !is_url(p) || self.prefs.on(P::AllowNetwork)),
                        )
                    }
                }
                _ => list.push(path.display().to_string()),
            }
        }
        if !list.is_empty() || subs.is_empty() {
            self.enqueue(list, append, false)
        }
        for path in subs {
            self.attach(path, Kind::Sub)
        }
    }
    pub(super) fn enqueue(&mut self, list: Vec<String>, append: bool, force: bool) {
        if list.is_empty() {
            self.notify(tr("No media found."));
            return;
        }
        if !append {
            self.stop();
            self.queue.clear();
            self.scroll(Scroll::Content).pos = 0.;
            self.thumbs.cancel();
            self.cache.clear();
        }
        let at = self.queue.add(list);
        if self.queue.items.len() == at {
            self.notify(tr("The queue is full."));
            return;
        }
        if force || !append && self.prefs.on(P::Autoplay) {
            self.play_at(at, None)
        } else {
            self.queue.index.get_or_insert(at);
            self.osd(format!(
                "{}{}",
                tr("Added to queue   "),
                self.queue.items.len() - at
            ));
        }
        if self.side.open && self.side.nav == Nav::Home {
            self.load_nav()
        }
        self.change();
    }
    pub(super) fn remove(&mut self, i: usize) {
        let current = Some(i) == self.queue.index;
        let active = self.active();
        if current {
            self.stop()
        }
        self.queue.erase(i);
        if current && !self.queue.items.is_empty() {
            let index = i.min(self.queue.items.len() - 1);
            self.queue.index = Some(index);
            if active {
                self.play_at(index, None)
            }
        }
        if self.side.open && self.side.nav == Nav::Home {
            self.load_nav()
        }
        self.change();
    }
    pub(super) fn favorite(&mut self, path: String) {
        if is_url(&path) {
            self.notify(tr("Only local files can be added to favorites."));
            return;
        }
        if let Some(index) = self.prefs.favorites.iter().position(|p| p == &path) {
            self.prefs.favorites.remove(index);
            self.osd(tr("Removed from favorites"))
        } else {
            self.prefs.favorites.push(path);
            self.osd(tr("Added to favorites"))
        }
        if self.side.open && self.side.nav == Nav::Home {
            self.load_nav()
        }
        self.change();
    }
    pub(super) fn thumbnail(&mut self, path: &str, picture: bool) -> Option<&Thumb> {
        if is_url(path) || path.starts_with(r"\\") || !files::kind(path).playable() {
            return None;
        }
        let entry = self.cache.entry(path.to_owned()).or_default();
        entry.used = self.now;
        if (!entry.asked || picture && !entry.image) && self.thumbs.request(path, picture, None) {
            entry.asked = true;
            entry.image |= picture
        }
        Some(entry)
    }
    fn previews(&mut self, g: &G) {
        let mut received = false;
        for row in self.thumbs.poll() {
            if row.position.is_some() {
                if self.queue.current().is_some_and(|x| x.path == row.path) {
                    self.preview = row.frame.and_then(|f| g.frame_bitmap(&f).ok());
                }
            } else if let Some(item) = self.cache.get_mut(&row.path) {
                item.duration = row.duration;
                if let Some(frame) = row.frame {
                    item.bitmap = g.frame_bitmap(&frame).ok()
                }
                received = true;
            }
            self.dirty = true
        }
        if received {
            // One pass for the entire batch, never in the per-row draw loop.
            for i in 0..self.queue.items.len() {
                let item = &self.queue.items[i];
                if item.duration == 0
                    && let Some(p) = self.cache.get(&item.path)
                    && p.duration > 0
                {
                    self.queue.set_duration(i, p.duration);
                }
            }
        }
        if self.cache.len() > 320 {
            let mut keys = self
                .cache
                .iter()
                .map(|(key, item)| (item.used, key.clone()))
                .collect::<Vec<_>>();
            keys.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            for (_, key) in keys.into_iter().take(self.cache.len() - 250) {
                self.cache.remove(&key);
            }
        }
    }

    fn sync_playback(&mut self) {
        if !(self.active() || self.generated != 0) {
            return;
        }
        let state = self.engine.state();
        if self.generated != state.generation {
            return;
        }
        if state.status != self.state.status
            || state.position / 1000 != self.state.position / 1000
            || state.selected != self.state.selected
            || !std::sync::Arc::ptr_eq(&state.details, &self.state.details)
            || self.panel.panel == Panel::Info
        {
            self.dirty = true
        }
        if state.error != self.state.error && !state.error.is_empty() {
            self.notify(state.error.clone())
        }
        self.state = state;
        match self.state.status {
            Status::Ended => {
                if let Some(item) = self.queue.current() {
                    self.prefs.resume.remove(&item.path.to_lowercase());
                }
                self.ready = false;
                self.advance(false, true);
                return;
            }
            Status::Stopped => {
                self.stop();
                return;
            }
            Status::Error => {
                self.generated = 0;
                return;
            }
            Status::Idle | Status::Opening => return,
            _ => {}
        }
        if !self.ready {
            self.ready = true;
            if let Some(item) = self.queue.current() {
                self.prefs.remember(&item.path)
            }
            self.change();
        }
        if let Some(i) = self.queue.index
            && self.state.length > 0
            && self.queue.items[i].duration != self.state.length
        {
            self.queue.set_duration(i, self.state.length);
        }
        if !matches!(self.pressed.key, A::Seek | A::MiniSeek)
            && (self.now >= self.pending_until
                || (self.display_time - self.state.position).abs() < 500)
        {
            self.display_time = self.state.position;
            self.pending_until = 0.;
        }
        if let (Some(a), Some(b)) = (self.loop_a, self.loop_b)
            && self.display_time >= b
            && self.playing()
        {
            self.seek(a)
        }
    }
    pub fn animating(&self) -> bool {
        [
            self.panel.motion,
            self.bars,
            self.tab_motion,
            self.view_motion,
            self.test_motion,
            self.choice.motion,
            self.side.motion,
        ]
        .iter()
        .any(|m| m.running(self.now))
            || self.toggles.iter().any(|m| m.running(self.now))
            || self.now - self.hot_since < 125. && self.hot != A::None && self.motion()
    }
    pub fn wait_ms(&self) -> u32 {
        if self.animating() {
            return 0;
        }
        if self.click_deadline > 0.
            || self.playing()
            || self.hover_ms >= 0
            || self.conversion.active.is_some()
        {
            return 24;
        }
        if self.browser.pending || self.side.busy || self.transfer.purpose.is_some() {
            return 14;
        }
        if self.field != Field::None
            || self.side.open
            || self.panel.panel != Panel::None
            || self.message_end > 0.
            || self.save_at > 0.
            || self.hot != A::None
        {
            return 70;
        }
        250
    }
    pub fn update(&mut self, g: &mut G) -> Result<()> {
        if self.previous_view.is_some() && !self.view_motion.running(self.now) {
            self.previous_view = None;
        }
        if !self.side.open && !self.side.motion.running(self.now) {
            self.side.expanded = false
        }
        if self.panel.closing && !self.panel.motion.running(self.now) {
            self.panel = Popup::default();
            self.dirty = true;
        }
        if self.engine.output.failed() && self.engine.output.direct() && self.engine.gpu_available {
            self.retry_video();
        }
        if self.now >= self.last_poll + 16. || self.dirty {
            self.sync_playback();
            self.last_poll = self.now;
        }
        if self.reset_frame {
            g.reset_video();
            self.reset_frame = false
        }
        if let Some(f) = self.engine.output.consume() {
            let direct = f.surface.is_some();
            if let Err(e) = g.upload(f) {
                if !direct {
                    return Err(e);
                }
                self.retry_video();
                g.reset_video();
            }
            self.dirty = true;
        }
        if let Some((devices, current)) = self.engine.devices() {
            self.devices = devices;
            self.device = current;
            self.dirty = true
        }
        self.previews(g);
        self.receive_listings();
        if let Some(active) = &mut self.conversion.active {
            if let Some(result) = active.poll() {
                self.conversion.status = match result {
                    Ok(()) => tr("File saved").into(),
                    Err(e) => e.to_string(),
                };
                self.conversion.active = None;
                self.notify(self.conversion.status.clone());
            }
            self.dirty = true;
        }
        if self.hover_ms >= 0
            && self.requested != self.hover_ms
            && self.now >= self.hover_since + 95.
            && self.prefs.on(P::TimelinePreview)
            && let Some(item) = self.queue.current()
            && item.kind == FileType::Video
        {
            self.requested = self.hover_ms;
            self.thumbs.request(&item.path, true, Some(self.hover_ms));
        }
        if self.sleep_until > 0. && self.now >= self.sleep_until {
            self.sleep_until = 0.;
            self.stop();
            self.notify(tr("Sleep timer"))
        }
        if self.click_deadline > 0. && self.now >= self.click_deadline {
            self.click_deadline = 0.;
            self.toggle_play()
        }
        if self.message_end > 0. && self.now >= self.message_end {
            self.message_end = 0.;
            self.message.clear();
            self.dirty = true
        }
        let hide = self.playing()
            && (self.full || self.mini || self.prefs.on(P::IdleBars))
            && !self.force_bars
            && !self.side.open
            && self.panel.panel == Panel::None
            && self.now - self.last_activity > self.prefs[P::HideTime] as f64 * 100.
            && self.pressed.key == A::None;
        if self.bar_hidden != hide {
            self.bar_hidden = hide;
            self.bars
                .toward(if hide { 0. } else { 1. }, self.now, self.ms(190.));
            self.dirty = true;
        }
        if self.save_at > 0. && self.now >= self.save_at && self.pressed.key == A::None {
            self.save();
        }
        if self.field != Field::None && self.now - self.blink >= 500. {
            self.blink += 500.;
            self.dirty = true
        }
        if self.hot != A::None
            && self.prefs.on(P::Hints)
            && self.now - self.hot_since >= 600.
            && self.now - self.hot_since < 690.
        {
            self.dirty = true
        }
        let animating = self.animating();
        self.dirty |= animating || self.was_playing;
        self.was_playing = animating;
        Ok(())
    }
}
