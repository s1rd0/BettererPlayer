//! Ownership boundaries for one media descriptor, player and decoder output.
use super::{
    Command, Details, Device, Instance, Kind, Output, Source, State, Status, Track, api,
    api::{Api, Handle, string},
    frames,
};
use crate::{
    files::{decode_file_url, display_name, is_url},
    settings::{LANGUAGES, P, Settings, tr},
};
use anyhow::{Result, ensure};
use std::{
    ffi::CString,
    ptr,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

pub(super) struct Media {
    pub owner: Arc<Instance>,
    pub raw: Handle,
}
impl Drop for Media {
    fn drop(&mut self) {
        unsafe { (self.owner.api.media_release)(self.raw) }
    }
}
impl Media {
    pub fn new(owner: Arc<Instance>, path: &str) -> Result<Self> {
        let name = CString::new(path)?;
        let api = &owner.api;
        let create = if is_url(path) {
            api.media_new_location
        } else {
            api.media_new_path
        };
        let raw = unsafe { create(owner.raw, name.as_ptr()) };
        ensure!(!raw.is_null(), "{}", tr("Could not load the file."));
        Ok(Self { owner, raw })
    }
    pub fn option(&self, s: &str) -> Result<()> {
        let opt = CString::new(format!(":{s}"))?;
        unsafe { (self.owner.api.media_add_option)(self.raw, opt.as_ptr()) };
        Ok(())
    }
    fn direct_video(&self, out: &Arc<Output>) -> Option<super::d3d::VideoOutput> {
        let api = &self.owner.api;
        if !api.indexed || !api.version().starts_with("3.0.24 ") {
            return None;
        }
        // Parse on the playback worker. A slow or unknown source uses vmem.
        unsafe {
            if (api.media_parse_with_options)(self.raw, 0, 350) != 0 {
                return None;
            }
            let until = Instant::now() + Duration::from_millis(400);
            while (api.media_get_parsed_status)(self.raw) == 0 {
                if Instant::now() >= until {
                    (api.media_parse_stop)(self.raw);
                    return None;
                }
                thread::sleep(Duration::from_millis(2));
            }
        }
        let info = self.info();
        if info.width == 0
            || info.height == 0
            || info.sar != 1.
            || info.width > 4096
            || info.height > 4096
            || u64::from(info.width) * u64::from(info.height) > 9_000_000
        {
            return None;
        }
        super::d3d::VideoOutput::new(out.clone(), info.width, info.height).ok()
    }
    pub fn info(&self) -> Details {
        let api = &self.owner.api;
        let mut d = Details {
            sar: 1.0,
            ..Details::default()
        };
        unsafe {
            let get = |key| api.take((api.media_get_meta)(self.raw, key));
            d.title = get(0);
            d.artist = get(1);
            d.album = get(4);
            let mut list = ptr::null_mut();
            let n = (api.media_tracks_get)(self.raw, &mut list);
            if !list.is_null() {
                for i in 0..n as usize {
                    let Some(track) = (*list.add(i)).as_ref() else {
                        continue;
                    };
                    if track.data.is_null() {
                        continue;
                    }
                    let codec = track
                        .codec
                        .to_le_bytes()
                        .into_iter()
                        .filter(|b| b.is_ascii_graphic())
                        .map(|b| b.to_ascii_uppercase() as char)
                        .collect();
                    if track.kind == 1 && d.width == 0 {
                        let v = &*track.data.cast::<api::VideoTrack>();
                        d.width = v.width;
                        d.height = v.height;
                        if v.sar_num != 0 && v.sar_den != 0 {
                            d.sar = v.sar_num as f32 / v.sar_den as f32
                        }
                        if v.fps_den != 0 {
                            d.fps = v.fps_num as f32 / v.fps_den as f32
                        }
                        d.video_codec = codec;
                    } else if track.kind == 0 && d.channels == 0 {
                        let a = &*track.data.cast::<api::AudioTrack>();
                        d.channels = a.channels;
                        d.rate = a.rate;
                        d.audio_codec = codec;
                    }
                }
                (api.media_tracks_release)(list, n);
            }
        }
        d
    }
    fn attachments(&self, k: Kind) -> Vec<String> {
        let mut files = vec![];
        if k == Kind::Video {
            return files;
        }
        let api = &self.owner.api;
        unsafe {
            let mut list = ptr::null_mut();
            let n = (api.media_slaves_get)(self.raw, &mut list);
            if !list.is_null() {
                for i in 0..n as usize {
                    if let Some(item) = (*list.add(i)).as_ref()
                        && item.kind == k as i32
                    {
                        files.push(decode_file_url(&string(item.uri)).unwrap_or_default());
                    }
                }
                (api.media_slaves_release)(list, n);
            }
        }
        files
    }
}

pub(super) struct Player {
    pub raw: Handle,
    pub media: Media,
    pub output: Option<Arc<Output>>,
    direct: Option<super::d3d::VideoOutput>,
    started: bool,
}
impl Player {
    pub fn new(media: Media, output: Option<Arc<Output>>) -> Result<Self> {
        Self::with_output(media, output, None)
    }
    fn with_output(
        media: Media,
        output: Option<Arc<Output>>,
        direct: Option<super::d3d::VideoOutput>,
    ) -> Result<Self> {
        let owner = &media.owner;
        let api = &owner.api;
        let raw = unsafe { (api.media_player_new)(owner.raw) };
        ensure!(!raw.is_null(), "libvlc_media_player_new");
        unsafe {
            if direct.is_none()
                && let Some(mail) = output.as_ref()
            {
                (api.video_set_callbacks)(
                    raw,
                    frames::lock,
                    None,
                    frames::display,
                    Arc::as_ptr(mail).cast_mut().cast(),
                );
                (api.video_set_format_callbacks)(raw, frames::setup, frames::clean);
            }
            (api.media_player_set_media)(raw, media.raw);
        }
        Ok(Self {
            raw,
            media,
            output,
            direct,
            started: false,
        })
    }
    pub fn start(&mut self) -> Result<()> {
        let api = &self.media.owner.api;
        ensure!(
            unsafe { (api.media_player_play)(self.raw) } == 0,
            "{} {}",
            tr("Could not play this media"),
            api.error()
        );
        self.started = true;
        Ok(())
    }
    pub fn status(&self) -> Status {
        Status::from_code(unsafe { (self.media.owner.api.media_player_get_state)(self.raw) })
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        let api = &self.media.owner.api;
        unsafe {
            if self.started {
                // VLC 3 probes for a video output at 200 ms intervals while
                // starting subtitles. Keep that output alive for one probe.
                if let Some(out) = &self.output
                    && out.thumbnail.is_none()
                    && self.status().active()
                    && (api.video_get_spu)(self.raw) >= 0
                {
                    let deadline = Instant::now() + Duration::from_millis(350);
                    while out.first.get().is_none() && Instant::now() < deadline {
                        thread::sleep(Duration::from_millis(3))
                    }
                    if let Some(first) = out.first.get()
                        && let Some(delay) = Duration::from_millis(215).checked_sub(first.elapsed())
                    {
                        thread::sleep(delay);
                    }
                    (api.video_set_spu)(self.raw, -1);
                }
                (api.media_player_stop)(self.raw);
            }
            (api.media_player_release)(self.raw);
        }
    }
}

pub(super) struct Session {
    player: Player,
    source: Source,
    settings: Box<Settings>,
    started: bool,
    pending_seek: Option<i64>,
    details: Arc<Details>,
    refresh: Instant,
    opened: Instant,
    error: String,
}
// SAFETY: this is an exclusive transfer of a player to its shutdown thread.
// Callbacks use the separately allocated thread-safe Output, never &Session.
unsafe impl Send for Session {}
impl Session {
    fn api(&self) -> &Api {
        &self.player.media.owner.api
    }
    fn raw(&self) -> Handle {
        self.player.raw
    }
    pub fn open(
        owner: Arc<Instance>,
        output: Arc<Output>,
        source: Source,
        s: Box<Settings>,
        device: &str,
    ) -> Result<Self> {
        let camera = source.camera.is_some();
        let media = Media::new(owner, if camera { "dshow://" } else { &source.path })?;
        let direct = if s.on(P::GpuVideo)
            && !camera
            && !is_url(&source.path)
            && crate::files::kind(&source.path) == crate::files::Kind::Video
        {
            media.direct_video(&output)
        } else {
            None
        };
        // VLC 3 creates vout as a child of the player. Per-media options
        // alone do not reach the output. Isolate COM handles per session.
        let mut media = media;
        let mut direct = direct;
        if let Some(video) = &direct {
            let mut opts = media.owner.options.clone();
            opts.extend(video.options().map(|s| format!("--{s}")));
            match Instance::create(media.owner.api.clone(), opts, media.owner.silent) {
                Ok(private) => media = Media::new(private, &source.path)?,
                Err(_) => direct = None,
            }
        }
        output
            .direct
            .store(direct.is_some(), std::sync::atomic::Ordering::Release);
        if let Some((video, audio)) = &source.camera {
            if !video.is_empty() {
                media.option(&format!("dshow-vdev={video}"))?
            }
            let audio = if audio.is_empty() { "none" } else { audio };
            media.option(&format!("dshow-adev={audio}"))?;
            media.option("live-caching=250")?;
        } else {
            for (name, k) in [
                ("network-caching", P::NetworkCache),
                ("file-caching", P::FileCache),
            ] {
                media.option(&format!("{name}={}", s[k]))?
            }
            media.option(if s.on(P::DropLate) {
                "drop-late-frames"
            } else {
                "no-drop-late-frames"
            })?;
            media.option(
                if direct.is_some() || (s.on(P::HwDecode) && !s.on(P::SubEnabled)) {
                    "avcodec-hw=any"
                } else {
                    "avcodec-hw=none"
                },
            )?;
            media.option(if s.on(P::SubAuto) {
                "sub-autodetect-file"
            } else {
                "no-sub-autodetect-file"
            })?;
            for (name, key) in [
                ("sub-language", P::SubLang),
                ("audio-language", P::AudioLang),
            ] {
                if s.on(key) {
                    media.option(&format!("{name}={}", LANGUAGES[s[key] as usize]))?
                }
            }
        }
        let player = Player::with_output(media, Some(output), direct)?;
        let now = Instant::now();
        let pending_seek = (source.time > 0).then_some(source.time);
        let mut session = Self {
            player,
            source,
            settings: s,
            started: false,
            pending_seek,
            details: Arc::default(),
            refresh: now,
            opened: now,
            error: String::new(),
        };
        if !device.is_empty() {
            session.set_device(device);
        }
        session.apply(P::Volume);
        session.apply(P::EqOn);
        session.player.start()?;
        Ok(session)
    }
    pub fn silence(&mut self) {
        unsafe {
            (self.api().audio_set_track)(self.raw(), -1);
        }
    }
    pub fn idle_devices(base: &Instance) -> (Vec<Device>, String) {
        unsafe {
            let player = (base.api.media_player_new)(base.raw);
            if player.is_null() {
                return (vec![], String::new());
            }
            let result = Self::enumerate(&base.api, player);
            (base.api.media_player_release)(player);
            result
        }
    }
    pub fn devices(&self) -> (Vec<Device>, String) {
        Self::enumerate(self.api(), self.raw())
    }
    fn enumerate(api: &Api, mp: Handle) -> (Vec<Device>, String) {
        unsafe {
            let first = (api.audio_output_device_enum)(mp);
            let mut row = first;
            let mut devices = vec![];
            while let Some(p) = row.as_ref() {
                if !p.id.is_null() {
                    let id = string(p.id);
                    let mut name = string(p.name);
                    if name.is_empty() {
                        name.clone_from(&id)
                    }
                    devices.push(Device { id, name });
                }
                row = p.next;
            }
            if !first.is_null() {
                (api.audio_output_device_list_release)(first)
            }
            let selected = api.take((api.audio_output_device_get)(mp));
            (devices, selected)
        }
    }
    fn set_device(&self, id: &str) {
        if let Ok(value) = CString::new(id) {
            unsafe { (self.api().audio_output_device_set)(self.raw(), ptr::null(), value.as_ptr()) }
        }
    }
    fn apply(&self, k: P) {
        let (api, mp, s) = (self.api(), self.raw(), &self.settings);
        unsafe {
            match k {
                P::Volume | P::Mute | P::Boost => {
                    (api.audio_set_mute)(mp, s[P::Mute]);
                    (api.audio_set_volume)(mp, s[P::Volume]);
                }
                P::Speed => {
                    (api.media_player_set_rate)(mp, s[k] as f32 * 0.01);
                }
                P::SubDelay => {
                    (api.video_set_spu_delay)(mp, s[k] as i64 * 1000);
                }
                P::AudioDelay => {
                    (api.audio_set_delay)(mp, s[k] as i64 * 1000);
                }
                P::SoundChannel => {
                    (api.audio_set_channel)(mp, s[k] + 1);
                }
                P::SubEnabled => {
                    if !s.on(k) {
                        (api.video_set_spu)(mp, -1);
                    } else if let Some(row) = self.tracks(Kind::Sub).iter().find(|r| r.id >= 0) {
                        self.select(Kind::Sub, row.id);
                    }
                }
                P::Deinterlace => {
                    (api.video_set_deinterlace)(mp, if s.on(k) { c"yadif" } else { c"" }.as_ptr())
                }
                P::Bright | P::ContrastVideo | P::Gamma | P::Saturation => {
                    let fields = [
                        (P::Bright, 2),
                        (P::ContrastVideo, 1),
                        (P::Saturation, 4),
                        (P::Gamma, 5),
                    ];
                    let enabled = fields.iter().any(|&(p, _)| s[p] != 100);
                    (api.video_set_adjust_int)(mp, 0, enabled.into());
                    if enabled {
                        for (key, index) in fields {
                            (api.video_set_adjust_float)(mp, index, s[key] as f32 * 0.01)
                        }
                    }
                }
                P::EqOn | P::EqGain => {
                    if !s.on(P::EqOn) {
                        (api.media_player_set_equalizer)(mp, ptr::null_mut());
                        return;
                    }
                    let eq = (api.audio_equalizer_new)();
                    if !eq.is_null() {
                        (api.audio_equalizer_set_preamp)(eq, s[P::EqGain] as f32 * 0.1);
                        for (i, &amp) in s.eq.iter().enumerate() {
                            (api.audio_equalizer_set_amp_at_index)(eq, amp as f32 * 0.1, i as u32);
                        }
                        (api.media_player_set_equalizer)(mp, eq);
                        (api.audio_equalizer_release)(eq);
                    }
                }
                _ => {}
            }
        }
    }

    fn tracks(&self, k: Kind) -> Vec<Track> {
        let (api, mp) = (self.api(), self.raw());
        let mut rows = vec![];
        unsafe {
            let get = match k {
                Kind::Sub => api.video_get_spu_description,
                Kind::Audio => api.audio_get_track_description,
                Kind::Video => api.video_get_track_description,
            };
            let first = get(mp);
            let mut entry = first;
            while let Some(row) = entry.as_ref() {
                let id = row.id;
                let mut name = if id < 0 {
                    tr("Disabled").to_string()
                } else {
                    string(row.name)
                };
                if name.is_empty() {
                    name = format!("{}{}", tr("Track "), id + 1)
                } else if let Some(t) = name.strip_prefix("Track ") {
                    name = format!("{}{t}", tr("Track "))
                }
                if let Some((head, lang)) = name.rsplit_once(" [") {
                    name = format!("{head} {}", tr(&format!("[{lang}")))
                }
                rows.push(Track {
                    id,
                    name,
                    external: String::new(),
                });
                entry = row.next;
            }
            if !first.is_null() {
                (api.track_description_list_release)(first)
            }
        }
        let external = self.player.media.attachments(k);
        // libVLC 3 does not map a slave to a specific track ID. Only label
        // tracks by file name when every stream is accounted for.
        if external.len() == rows.iter().filter(|r| r.id >= 0).count() {
            for (row, path) in rows.iter_mut().filter(|r| r.id >= 0).zip(external) {
                if !path.is_empty() {
                    row.name = display_name(&path);
                    row.external = path;
                }
            }
        }
        rows
    }
    fn chapters(&self) -> Vec<(i64, String)> {
        let (api, mp) = (self.api(), self.raw());
        let mut chapters = vec![];
        unsafe {
            let mut list = ptr::null_mut();
            let count = (api.media_player_get_full_chapter_descriptions)(mp, -1, &mut list);
            let total = if count > 0 {
                count
            } else {
                (api.media_player_get_chapter_count)(mp)
            };
            for i in 0..total.min(50000) {
                let row = if !list.is_null() && i < count {
                    (*list.add(i as usize)).as_ref()
                } else {
                    None
                };
                let mut name = row.map_or_else(String::new, |c| string(c.name).trim().to_string());
                if name.is_empty() {
                    name = format!("{}{}", tr("Chapter "), i + 1)
                }
                chapters.push((row.map_or(-1, |c| c.time), name));
            }
            if !list.is_null() {
                (api.chapter_descriptions_release)(list, count.max(0) as u32)
            }
        }
        chapters
    }
    fn seek(&self, time: i64) -> bool {
        let (api, mp) = (self.api(), self.raw());
        unsafe {
            if (api.media_player_is_seekable)(mp) == 0 {
                return false;
            }
            let length = (api.media_player_get_length)(mp);
            (api.media_player_set_time)(
                mp,
                time.clamp(0, if length > 0 { length - 1 } else { i64::MAX }),
            );
        }
        true
    }
    fn select(&self, kind: Kind, id: i32) -> bool {
        let (api, mp) = (self.api(), self.raw());
        let change = match kind {
            Kind::Sub => api.video_set_spu,
            Kind::Video => api.video_set_track,
            Kind::Audio => api.audio_set_track,
        };
        unsafe {
            if change(mp, id) != 0 {
                return false;
            }
            if kind == Kind::Sub {
                let time = (api.media_player_get_time)(mp);
                if time > 0 {
                    self.seek(time);
                }
            }
        }
        true
    }
    fn attach(&self, k: Kind, path: &str) -> bool {
        if k == Kind::Video || is_url(path) {
            return false;
        }
        let key = path.to_lowercase();
        if let Some(row) = self
            .tracks(k)
            .iter()
            .find(|r| !r.external.is_empty() && r.external.to_lowercase() == key)
        {
            return self.select(k, row.id);
        }
        if self
            .player
            .media
            .attachments(k)
            .iter()
            .any(|p| p.to_lowercase() == key)
        {
            return true;
        }
        let Ok(file) = Media::new(self.player.media.owner.clone(), path) else {
            return false;
        };
        let api = self.api();
        unsafe {
            let uri = (api.media_get_mrl)(file.raw);
            if uri.is_null() {
                return false;
            }
            let result = (api.media_player_add_slave)(self.raw(), k as i32, uri, true);
            (api.free)(uri.cast());
            result == 0
        }
    }
    pub fn command(&mut self, c: Command) {
        let mp = self.raw();
        let refresh = !matches!(
            c,
            Command::Configure(..) | Command::Seek(_) | Command::Pause(_)
        );
        match c {
            Command::Configure(settings, k) => {
                self.settings = settings;
                self.apply(k)
            }
            Command::Pause(p) => {
                self.source.paused = p;
                if self.started {
                    unsafe { (self.api().media_player_set_pause)(mp, p.into()) }
                }
            }
            Command::Seek(ms) => {
                self.pending_seek = if self.started && self.seek(ms) {
                    None
                } else {
                    Some(ms)
                }
            }
            Command::Step => unsafe { (self.api().media_player_next_frame)(mp) },
            Command::Chapter(n) => unsafe { (self.api().media_player_set_chapter)(mp, n) },
            Command::Title(n) => unsafe { (self.api().media_player_set_title)(mp, n) },
            Command::Navigate(n) => unsafe { (self.api().media_player_navigate)(mp, n) },
            Command::Select(k, id) => {
                self.select(k, id);
            }
            Command::Attach(k, file) => {
                if !self.started {
                    if k == Kind::Sub {
                        self.source.subtitles.push(file)
                    } else {
                        self.source.audio.push(file)
                    }
                } else if !self.attach(k, &file) {
                    self.error = tr("Could not load the file.").into()
                }
            }
            Command::Device(id) => self.set_device(&id),
            Command::Devices | Command::Refresh => {}
        }
        if refresh {
            self.refresh = Instant::now();
        }
    }
    fn initialize(&mut self) {
        self.started = true;
        for key in [P::Volume, P::Speed, P::Bright, P::AudioDelay, P::SubDelay] {
            self.apply(key)
        }
        for key in [P::Deinterlace, P::SoundChannel] {
            if self.settings.on(key) {
                self.apply(key)
            }
        }
        for path in &self.source.subtitles {
            self.attach(Kind::Sub, path);
        }
        for path in &self.source.audio {
            self.attach(Kind::Audio, path);
        }
        for k in Kind::ALL {
            if let Some(id) = self.source.selection[k as usize] {
                self.select(k, id);
            }
        }
        if !self.settings.on(P::SubEnabled) {
            self.apply(P::SubEnabled)
        }
        if let Some(ms) = self.pending_seek
            && self.seek(ms)
        {
            self.pending_seek = None
        }
        if self.source.paused {
            unsafe { (self.api().media_player_set_pause)(self.raw(), 1) }
        }
    }
    pub fn poll(&mut self, generation: u64) -> State {
        let mut status = self.player.status();
        if status == Status::Idle && !self.started {
            status = Status::Opening
        }
        if matches!(status, Status::Playing | Status::Paused) {
            if !self.started {
                self.initialize();
            }
            if let Some(ms) = self.pending_seek
                && self.seek(ms)
            {
                self.pending_seek = None
            }
            if Instant::now() >= self.refresh {
                let mut info = self.player.media.info();
                info.tracks = Kind::ALL.map(|k| self.tracks(k));
                info.chapters = self.chapters();
                info.titles =
                    unsafe { (self.api().media_player_get_title_count)(self.raw()) }.max(0);
                self.details = Arc::new(info);
                self.refresh = Instant::now()
                    + Duration::from_millis(if self.opened.elapsed().as_secs() < 2 {
                        185
                    } else {
                        1200
                    });
            }
        }
        if self.player.direct.is_some()
            && let Some(out) = &self.player.output
            && out.produced() == 0
            && (status == Status::Error || self.opened.elapsed() > Duration::from_secs(3))
        {
            out.failed.store(true, std::sync::atomic::Ordering::Release);
        }
        let notice = self.player.media.owner.notice();
        if !notice.is_empty() {
            self.error = notice
        }
        if status == Status::Error && self.error.is_empty() {
            self.error = tr("Could not play this media").into()
        }
        let (api, mp) = (self.api(), self.raw());
        unsafe {
            let mut stats = api::Stats::default();
            (api.media_get_stats)(self.player.media.raw, &mut stats);
            State {
                generation,
                status,
                stats,
                details: self.details.clone(),
                error: self.error.clone(),
                position: (api.media_player_get_time)(mp).max(0),
                length: (api.media_player_get_length)(mp).max(0),
                seekable: (api.media_player_is_seekable)(mp) != 0,
                chapter: (api.media_player_get_chapter)(mp),
                title: (api.media_player_get_title)(mp),
                selected: [
                    (api.video_get_spu)(mp),
                    (api.audio_get_track)(mp),
                    (api.video_get_track)(mp),
                ],
            }
        }
    }
}
