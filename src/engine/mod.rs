//! Playback commands run on one worker. libVLC objects never reach the UI.
mod api;
mod d3d;
mod frames;
mod jobs;
mod session;

use crate::{
    files::{disc_url, is_url, stream_url},
    settings::{COLORS, ENCODINGS, P, Settings, tr},
};
use anyhow::{Result, bail, ensure};
use api::{Api, Handle};
pub use frames::{FRAME_READY, Frame, Output};
pub use jobs::{Conversion, Thumbnails};
use session::Session;
use std::{
    ffi::CString,
    path::Path,
    ptr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

pub struct Apartment(bool);
impl Apartment {
    pub fn new() -> Self {
        use windows_sys::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        Self(unsafe { CoInitializeEx(ptr::null(), COINIT_MULTITHREADED as u32) } >= 0)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { windows_sys::Win32::System::Com::CoUninitialize() }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Kind {
    Sub = 0,
    Audio = 1,
    Video = 2,
}
impl Kind {
    pub const ALL: [Self; 3] = [Self::Sub, Self::Audio, Self::Video];
}
#[derive(Clone, Debug)]
pub struct Track {
    pub id: i32,
    pub name: String,
    pub external: String,
}
#[derive(Default, Debug)]
pub struct Details {
    pub tracks: [Vec<Track>; 3],
    pub chapters: Vec<(i64, String)>,
    pub width: u32,
    pub height: u32,
    pub channels: u32,
    pub rate: u32,
    pub sar: f32,
    pub fps: f32,
    pub video_codec: String,
    pub audio_codec: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub titles: i32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Idle,
    Opening,
    Playing,
    Paused,
    Stopped,
    Ended,
    Error,
}
impl Status {
    fn from_code(n: i32) -> Self {
        match n {
            0 => Self::Idle,
            1 | 2 => Self::Opening,
            3 => Self::Playing,
            4 => Self::Paused,
            5 => Self::Stopped,
            6 => Self::Ended,
            _ => Self::Error,
        }
    }
    pub fn active(self) -> bool {
        matches!(self, Self::Opening | Self::Playing | Self::Paused)
    }
}
#[derive(Clone, Debug, Default)]
pub struct State {
    pub generation: u64,
    pub status: Status,
    pub position: i64,
    pub length: i64,
    pub seekable: bool,
    pub chapter: i32,
    pub title: i32,
    pub selected: [i32; 3],
    pub details: Arc<Details>,
    pub stats: api::Stats,
    pub error: String,
}
impl State {
    pub fn tracks(&self, k: Kind) -> &[Track] {
        &self.details.tracks[k as usize]
    }
    pub fn selected(&self, k: Kind) -> i32 {
        self.selected[k as usize]
    }
}
#[derive(Default)]
pub struct Source {
    pub path: String,
    pub time: i64,
    pub paused: bool,
    pub subtitles: Vec<String>,
    pub audio: Vec<String>,
    pub camera: Option<(String, String)>,
    pub selection: [Option<i32>; 3],
}
impl Source {
    pub fn file(path: &str) -> Self {
        Self {
            path: path.to_string(),
            ..Self::default()
        }
    }
}
#[derive(Debug)]
pub struct Preset {
    pub name: String,
    pub preamp: i32,
    pub bands: [i32; 10],
}
pub struct Device {
    pub id: String,
    pub name: String,
}

pub enum Command {
    Pause(bool),
    Step,
    Seek(i64),
    Select(Kind, i32),
    Attach(Kind, String),
    Chapter(i32),
    Title(i32),
    Navigate(u32),
    Device(String),
    Devices,
    Refresh,
    Configure(Box<Settings>, P),
}
enum Request {
    Open(u64, Box<Source>, Box<Settings>, Arc<Output>),
    Control(Command),
    Stop(u64),
    Quit,
}

struct CallbackContext {
    api: Arc<Api>,
    notice: Mutex<String>,
}
impl CallbackContext {
    unsafe fn handle(p: Handle, id: Handle, text: &str) {
        unsafe {
            let ctx = &*p.cast::<Self>();
            if !id.is_null() {
                (ctx.api.dialog_dismiss)(id);
            }
            if !text.is_empty() {
                *ctx.notice.lock().unwrap_or_else(|e| e.into_inner()) = tr(text).to_string();
            }
        }
    }
}
unsafe extern "C" fn error(p: Handle, title: api::Text, _: api::Text) {
    unsafe {
        CallbackContext::handle(p, ptr::null_mut(), &api::string(title));
    }
}
unsafe extern "C" fn login(
    p: Handle,
    id: Handle,
    _: api::Text,
    _: api::Text,
    _: api::Text,
    _: bool,
) {
    unsafe {
        CallbackContext::handle(p, id, "This source requires a login.");
    }
}
unsafe extern "C" fn question(
    p: Handle,
    id: Handle,
    _: api::Text,
    _: api::Text,
    _: i32,
    _: api::Text,
    _: api::Text,
    _: api::Text,
) {
    unsafe {
        CallbackContext::handle(p, id, "This source requires confirmation.");
    }
}
unsafe extern "C" fn cancel(p: Handle, id: Handle) {
    unsafe {
        CallbackContext::handle(p, id, "");
    }
}
static DIALOGS: api::Dialogs = api::Dialogs {
    error,
    login,
    question,
    progress: None,
    cancel,
    update: None,
};
pub(super) struct Instance {
    api: Arc<Api>,
    raw: Handle,
    context: Box<CallbackContext>,
    options: Vec<String>,
    silent: bool,
}
// SAFETY: libVLC supports creating independent players on different threads
// with a shared instance. The context is pinned by Box and only contains a
// read-only function table and a mutex. No raw handle escapes this module.
unsafe impl Send for Instance {}
unsafe impl Sync for Instance {}
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            (self.api.dialog_set_callbacks)(self.raw, ptr::null(), ptr::null_mut());
            (self.api.release)(self.raw);
        }
    }
}
impl Instance {
    fn options(s: &Settings, indexed: bool, silent: bool) -> Vec<String> {
        let mut options = [
            "--ignore-config",
            "--no-media-library",
            "--no-video-title-show",
            "--no-osd",
            "--no-metadata-network-access",
            "--no-video-deco",
            "--no-snapshot-preview",
            "--no-mouse-events",
            "--no-keyboard-events",
            "--no-lua",
            "--quiet",
            "--stats",
        ]
        .map(String::from)
        .to_vec();
        if indexed {
            options.push("--no-plugins-scan".into());
        }
        if silent {
            options.push("--aout=dummy".into());
        }
        for (k, v) in [
            (
                "freetype-rel-fontsize",
                [20, 18, 16, 12, 6][s[P::SubSize] as usize],
            ),
            ("freetype-color", COLORS[s[P::SubColor] as usize]),
            ("freetype-opacity", s[P::SubOpacity] * 255 / 100),
            ("freetype-background-opacity", s[P::SubBack] * 255 / 100),
            ("freetype-outline-thickness", s[P::SubOutline] * 2),
            ("sub-margin", s[P::SubPosition]),
        ] {
            options.push(format!("--{k}={v}"))
        }
        options.push(
            if s.on(P::SubBold) {
                "--freetype-bold"
            } else {
                "--no-freetype-bold"
            }
            .into(),
        );
        if s.on(P::SubEncoding) {
            options.push(format!(
                "--subsdec-encoding={}",
                ENCODINGS[s[P::SubEncoding] as usize]
            ));
        }
        options
    }
    fn create(api: Arc<Api>, options: Vec<String>, silent: bool) -> Result<Arc<Self>> {
        let words = options
            .iter()
            .map(|x| CString::new(x.as_str()))
            .collect::<Result<Vec<_>, _>>()?;
        let ptrs = words.iter().map(|x| x.as_ptr()).collect::<Vec<_>>();
        let raw = unsafe { (api.new)(ptrs.len() as i32, ptrs.as_ptr()) };
        ensure!(
            !raw.is_null(),
            "{}{}",
            tr("Cannot start libVLC. "),
            api.error()
        );
        let context = Box::new(CallbackContext {
            api: api.clone(),
            notice: Mutex::default(),
        });
        unsafe {
            (api.set_user_agent)(
                raw,
                c"Betterer Player".as_ptr(),
                concat!("BettererPlayer/", env!("CARGO_PKG_VERSION"), "\0")
                    .as_ptr()
                    .cast(),
            );
            (api.dialog_set_callbacks)(raw, &DIALOGS, ptr::from_ref(&*context).cast_mut().cast());
        }
        Ok(Arc::new(Self {
            api,
            raw,
            context,
            options,
            silent,
        }))
    }
    fn notice(&self) -> String {
        std::mem::take(
            &mut *self
                .context
                .notice
                .lock()
                .unwrap_or_else(|e| e.into_inner()),
        )
    }
    fn presets(&self) -> Vec<Preset> {
        let api = &self.api;
        unsafe {
            (0..(api.audio_equalizer_get_preset_count)())
                .filter_map(|i| {
                    let eq = (api.audio_equalizer_new_from_preset)(i);
                    if eq.is_null() {
                        return None;
                    }
                    let name = api::string((api.audio_equalizer_get_preset_name)(i));
                    let preamp = ((api.audio_equalizer_get_preamp)(eq) * 10.).round() as i32;
                    let bands = std::array::from_fn(|b| {
                        ((api.audio_equalizer_get_amp_at_index)(eq, b as u32) * 10.).round() as i32
                    });
                    (api.audio_equalizer_release)(eq);
                    Some(Preset {
                        name,
                        preamp,
                        bands,
                    })
                })
                .collect()
        }
    }
}

struct Shared {
    generation: AtomicU64,
    state: Mutex<State>,
    devices: Mutex<Option<(Vec<Device>, String)>>,
}
pub struct Engine {
    base: Arc<Instance>,
    directory: std::path::PathBuf,
    worker: Option<thread::JoinHandle<()>>,
    tx: mpsc::Sender<Request>,
    shared: Arc<Shared>,
    pub output: Arc<Output>,
    pub gpu_available: bool,
    pub presets: Vec<Preset>,
    pub frequencies: [f32; 10],
    pub version: String,
    hwnd: usize,
    generation: u64,
}
impl Engine {
    pub fn new(dir: Option<&Path>, silent: bool, hwnd: usize) -> Result<Self> {
        let directory = crate::runtime::resolve(dir, silent)?;
        let api = Arc::new(Api::load(&directory)?);
        let options = Instance::options(&Settings::default(), api.indexed, silent);
        let base = Instance::create(api.clone(), options, silent)?;
        let presets = base.presets();
        let frequencies =
            std::array::from_fn(|b| unsafe { (api.audio_equalizer_get_band_frequency)(b as u32) });
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Shared {
            generation: AtomicU64::default(),
            state: Mutex::default(),
            devices: Mutex::default(),
        });
        let worker = thread::Builder::new().name("playback".into()).spawn({
            let (base, shared) = (base.clone(), shared.clone());
            move || run(base, shared, rx)
        })?;
        Ok(Self {
            base,
            directory,
            worker: Some(worker),
            tx,
            shared,
            output: Arc::default(),
            gpu_available: false,
            presets,
            frequencies,
            hwnd,
            generation: 0,
            version: api.version(),
        })
    }
    fn advance(&mut self, status: Status) {
        self.output.window.store(0, Ordering::Relaxed);
        self.generation += 1;
        self.shared
            .generation
            .store(self.generation, Ordering::Release);
        self.output = Arc::default();
        self.output.window.store(self.hwnd, Ordering::Relaxed);
        *self.shared.state.lock().unwrap() = State {
            generation: self.generation,
            status,
            selected: [-1; 3],
            ..State::default()
        };
    }
    pub fn open(&mut self, source: Source, s: &Settings) -> Result<()> {
        if source.camera.is_none() {
            if source.path.is_empty() || source.path.contains('\0') {
                bail!("{}", tr("Could not load the file."))
            }
            if is_url(&source.path)
                && !disc_url(&source.path)
                && (!s.on(P::AllowNetwork) || !stream_url(&source.path))
            {
                bail!("{}", tr("Network playback is disabled."))
            }
        }
        self.advance(Status::Opening);
        let mut settings = s.playback();
        if !self.gpu_available {
            settings.set(P::GpuVideo, 0);
        }
        self.tx
            .send(Request::Open(
                self.generation,
                Box::new(source),
                settings,
                self.output.clone(),
            ))
            .map_err(|_| anyhow::anyhow!("Playback thread unavailable"))
    }
    pub fn stop(&mut self) {
        self.advance(Status::Idle);
        let _ = self.tx.send(Request::Stop(self.generation));
    }
    pub fn send(&self, c: Command) {
        let _ = self.tx.send(Request::Control(c));
    }
    pub fn state(&self) -> State {
        self.shared.state.lock().unwrap().clone()
    }
    pub fn devices(&self) -> Option<(Vec<Device>, String)> {
        self.shared.devices.lock().unwrap().take()
    }
    pub fn thumbnails(&self) -> Thumbnails {
        Thumbnails::new(self.base.clone())
    }
    pub fn convert(&self, source: &Path, dest: &Path, format: u8) -> Result<Conversion> {
        Conversion::start(self.base.clone(), source, dest, format)
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.output.window.store(0, Ordering::Relaxed);
        self.shared.generation.store(u64::MAX, Ordering::Release);
        let _ = self.tx.send(Request::Quit);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

// Stop old outputs off the playback thread. The two slots bound memory during
// fast repeated Next requests, including when a subtitle decoder is starting.
fn retire(old: Option<Session>, jobs: &mut [Option<thread::JoinHandle<()>>; 2], slot: &mut usize) {
    let Some(mut player) = old else { return };
    player.silence();
    if let Some(worker) = jobs[*slot].take() {
        let _ = worker.join();
    }
    jobs[*slot] = Some(thread::spawn(move || {
        let _com = Apartment::new();
        drop(player);
    }));
    *slot = 1 - *slot;
}
fn run(base: Arc<Instance>, shared: Arc<Shared>, rx: mpsc::Receiver<Request>) {
    let _com = Apartment::new();
    let mut current: Option<Session> = None;
    let mut styled = base.clone();
    let (mut slot, mut retiring) = (0, [None, None]);
    let mut generation = 0;
    let mut device = String::new();
    let mut update = Instant::now();
    loop {
        let wait = if current.is_some() {
            update.saturating_duration_since(Instant::now())
        } else {
            Duration::from_secs(60)
        };
        match rx.recv_timeout(wait) {
            Ok(Request::Quit) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Ok(Request::Stop(id)) => {
                generation = id;
                retire(current.take(), &mut retiring, &mut slot);
            }
            Ok(Request::Open(id, source, settings, output)) => {
                if id != shared.generation.load(Ordering::Acquire) {
                    continue;
                }
                generation = id;
                retire(current.take(), &mut retiring, &mut slot);
                let options = Instance::options(&settings, base.api.indexed, base.silent);
                let result = (|| -> Result<Session> {
                    if options != styled.options {
                        styled = if options == base.options {
                            base.clone()
                        } else {
                            Instance::create(base.api.clone(), options, base.silent)?
                        };
                    }
                    styled.notice();
                    Session::open(styled.clone(), output, *source, settings, &device)
                })();
                match result {
                    Ok(player) => current = Some(player),
                    Err(e) => {
                        let mut state = shared.state.lock().unwrap();
                        if state.generation == id {
                            state.status = Status::Error;
                            state.error = e.to_string();
                        }
                    }
                }
                update = Instant::now();
            }
            Ok(Request::Control(Command::Devices)) => {
                let list = if let Some(player) = &current {
                    player.devices()
                } else {
                    Session::idle_devices(&base)
                };
                *shared.devices.lock().unwrap() = Some(list);
            }
            Ok(Request::Control(command)) => {
                if let Command::Device(id) = &command {
                    device.clone_from(id)
                }
                if let Some(ref mut player) = current
                    && generation == shared.generation.load(Ordering::Acquire)
                {
                    player.command(command);
                    update = Instant::now();
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if Instant::now() >= update
            && let Some(player) = &mut current
        {
            let state = player.poll(generation);
            let delay = match state.status {
                Status::Playing | Status::Opening => 24,
                Status::Paused => 90,
                _ => 300,
            };
            let mut dest = shared.state.lock().unwrap();
            if dest.generation == generation {
                *dest = state
            }
            update = Instant::now() + Duration::from_millis(delay);
        }
    }
    drop(current);
    for job in retiring.into_iter().flatten() {
        let _ = job.join();
    }
}

pub fn check(dir: Option<&Path>, path: &Path) -> Result<()> {
    ensure!(path.is_file(), "A local media file is required.");
    let mut engine = Engine::new(dir, true, 0)?;
    let source = Source::file(&std::path::absolute(path)?.display().to_string());
    engine.open(source, &Settings::default())?;
    let start = Instant::now();
    loop {
        let state = engine.state();
        if let Some(frame) = engine.output.consume() {
            ensure!(
                frame.width > 0 && frame.height > 0 && !frame.bytes().is_empty(),
                "Invalid video frame"
            );
            let plugin = engine
                .directory
                .join("plugins/video_output/libvmem_plugin.dll");
            api::check_output_module(&plugin)?;
            return Ok(());
        }
        ensure!(
            state.status != Status::Error,
            "Playback failed. {}",
            state.error
        );
        ensure!(
            start.elapsed() < Duration::from_secs(10),
            "Timed out waiting for video."
        );
        thread::sleep(Duration::from_millis(4));
    }
}
#[cfg(test)]
mod tests;
