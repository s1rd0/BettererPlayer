//! The UI and window state are owned by the message thread. Workers publish
//! decoded frames, file listings and small playback snapshots independently.
mod actions;
mod browse;
mod controls;
mod dialogs;
mod events;
mod keys;
mod library;
mod model;
mod panels;
mod playback;
mod player;
mod preferences;
#[cfg(test)]
mod tests;
use crate::{
    engine::{self, Command, Engine, Kind, Source, State, Status, Thumbnails},
    files::{self, Kind as FileType, Listing, Purpose, Queue, display_name, is_url},
    render::{
        self,
        Align::{Center, Left, Right},
        Bitmap, Lens, Motion, Rect, Renderer as G, rect, smooth,
    },
    settings::{self, ACCENTS, P, Settings, tr},
};
use anyhow::Result;
use model::*;
pub use model::{Location, Modifiers, WindowOp};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Instant,
};

const APP_NAME: &str = "Betterer Player";
const VERSION: &str = env!("CARGO_PKG_VERSION");
fn timestamp(ms: i64, hour: bool) -> String {
    let t = ms.max(0) / 1000;
    if hour || t >= 3600 {
        format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    } else {
        format!("{:02}:{:02}", t / 60, t % 60)
    }
}
fn parse_time(s: &str) -> Option<i64> {
    let mut t = 0i64;
    let parts: Vec<_> = s.trim().split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    for (i, p) in parts.iter().enumerate() {
        let n = p.parse::<i64>().ok()?;
        if n < 0 || i > 0 && n >= 60 {
            return None;
        }
        t = t.checked_mul(60)?.checked_add(n)?;
    }
    t.checked_mul(1000)
}
fn blend(a: u32, b: u32, t: f32) -> u32 {
    let part = |n: u32| {
        render::lerp(
            ((a >> n) & 255) as f32,
            ((b >> n) & 255) as f32,
            t.clamp(0., 1.),
        )
        .round() as u32
    };
    part(16) << 16 | part(8) << 8 | part(0)
}

pub struct App {
    pub prefs: Settings,
    pub engine: Engine,
    pub state: State,
    thumbs: Thumbnails,
    location: Location,
    queue: Queue,
    playlist: Vec<String>,
    browser: Browser,
    side: Side,
    transfer: Transfer,
    conversion: Conversion,
    cache: HashMap<String, Thumb>,
    preview: Option<Bitmap>,
    hover_ms: i64,
    requested: i64,
    hover_since: f64,
    devices: Vec<engine::Device>,
    device: String,
    eq_preset: Option<usize>,
    optical: Vec<PathBuf>,
    drive: usize,
    disc: usize,
    pub now: f64,
    start: Instant,
    screen: Rect,
    video: Rect,
    seek_bar: Rect,
    bottom: Rect,
    panel: Popup,
    back: Option<(Panel, usize)>,
    choice: Choice,
    prompt: Prompt,
    page: Page,
    scrolls: [ScrollBar; Scroll::Count as usize],
    edits: [Input; Field::Count as usize],
    field: Field,
    edit_box: Rect,
    blink: f64,
    keys: Vec<u16>,
    recording: Option<usize>,
    hits: Vec<Hit>,
    clips: Vec<Rect>,
    hot: A,
    hot_since: f64,
    pressed: Hit,
    focus: A,
    mouse: (f32, f32),
    down: (f32, f32),
    drag_target: Option<usize>,
    scroll_grab: f32,
    keyboard: bool,
    click_deadline: f64,
    held_mods: Modifiers,
    pub ops: Vec<WindowOp>,
    pub full: bool,
    pub mini: bool,
    pub maximized: bool,
    pub minimized_pause: bool,
    pub system_motion: bool,
    pub system_light: bool,
    pub dirty: bool,
    pub quit: bool,
    pub testing: bool,
    last_activity: f64,
    bar_hidden: bool,
    force_bars: bool,
    bars: Motion,
    tab_motion: Motion,
    tab_origin: Rect,
    previous_tab: usize,
    test_motion: Motion,
    test_origin: Rect,
    test_dest: Option<Rect>,
    toggles: [Motion; P::ALL.len()],
    view_motion: Motion,
    previous_view: Option<library::PreviousLibrary>,
    view_origin: Rect,
    view_dest: Rect,
    message: String,
    message_end: f64,
    save_at: f64,
    keys_dirty: bool,
    sleep_until: f64,
    loop_a: Option<i64>,
    loop_b: Option<i64>,
    display_time: i64,
    pending_until: f64,
    reset_frame: bool,
    sort_desc: bool,
    generated: u64,
    ready: bool,
    was_playing: bool,
    last_poll: f64,
}
impl App {
    pub fn new(prefs: Settings, location: Location, engine: Engine, testing: bool) -> Self {
        settings::language(prefs[P::Language]);
        let thumbs = engine.thumbnails();
        let keys = keys::load(&prefs.dir);
        let mut browser = Browser {
            places: location.places.clone(),
            ..Browser::default()
        };
        browser.places.extend(
            files::drives(false)
                .into_iter()
                .map(|d| (d.display().to_string(), d)),
        );
        let side = Side {
            history: vec![Nav::Home],
            ..Side::default()
        };
        let mut bars = Motion::default();
        bars.direct(1.);
        let mut app = Self {
            prefs,
            engine,
            state: State::default(),
            thumbs,
            location,
            queue: Queue::default(),
            playlist: vec![],
            browser,
            side,
            transfer: Transfer::default(),
            conversion: Conversion::default(),
            cache: HashMap::new(),
            preview: None,
            hover_ms: -1,
            requested: -1,
            hover_since: 0.,
            devices: vec![],
            device: String::new(),
            eq_preset: None,
            optical: vec![],
            drive: 0,
            disc: 0,
            now: 0.,
            start: Instant::now(),
            screen: rect(0., 0., 1280., 720.),
            video: Rect::default(),
            seek_bar: Rect::default(),
            bottom: Rect::default(),
            panel: Popup::default(),
            back: None,
            choice: Choice::default(),
            prompt: Prompt::default(),
            page: Page::General,
            scrolls: std::array::from_fn(|_| ScrollBar::default()),
            edits: std::array::from_fn(|_| Input::default()),
            field: Field::None,
            edit_box: Rect::default(),
            blink: 0.,
            keys,
            recording: None,
            hits: Vec::with_capacity(150),
            clips: vec![],
            hot: A::None,
            hot_since: 0.,
            pressed: Hit::default(),
            focus: A::None,
            mouse: (-100., -100.),
            down: (0., 0.),
            drag_target: None,
            scroll_grab: 0.,
            keyboard: false,
            click_deadline: 0.,
            held_mods: Modifiers::default(),
            ops: vec![],
            full: false,
            mini: false,
            maximized: false,
            minimized_pause: false,
            system_motion: true,
            system_light: false,
            dirty: true,
            quit: false,
            testing,
            last_activity: 0.,
            bar_hidden: false,
            force_bars: false,
            bars,
            tab_motion: Motion::default(),
            tab_origin: Rect::default(),
            previous_tab: 0,
            test_motion: Motion::default(),
            test_origin: Rect::default(),
            test_dest: None,
            toggles: [Motion::default(); P::ALL.len()],
            view_motion: Motion::default(),
            previous_view: None,
            view_origin: Rect::default(),
            view_dest: Rect::default(),
            message: String::new(),
            message_end: 0.,
            save_at: 0.,
            keys_dirty: false,
            sleep_until: 0.,
            loop_a: None,
            loop_b: None,
            display_time: 0,
            pending_until: 0.,
            reset_frame: true,
            sort_desc: false,
            generated: 0,
            ready: false,
            was_playing: false,
            last_poll: 0.,
        };
        app.tab_motion.direct(1.);
        app.test_motion.direct(1.);
        app.view_motion.direct(1.);
        app
    }
    pub fn start(&mut self, files: Vec<String>) {
        if !files.is_empty() {
            self.open_files(files, false);
        } else {
            if self.prefs.on(P::RestoreQueue) {
                self.queue.add(self.prefs.session.clone());
            }
            self.queue.index = (!self.queue.items.is_empty()).then_some(0);
            if !self.prefs.on(P::Welcome) {
                self.show(Panel::Onboard, 0, Rect::default())
            }
        }
        if self.prefs.on(P::AlwaysTop) {
            self.ops.push(WindowOp::Top(true))
        }
    }
    pub fn clock(&mut self) {
        self.now = self.start.elapsed().as_secs_f64() * 1000.;
    }
    fn active(&self) -> bool {
        self.state.status.active()
    }
    pub fn playing(&self) -> bool {
        matches!(self.state.status, Status::Playing | Status::Opening)
    }
    pub fn playing_video(&self) -> bool {
        self.playing() && self.state.details.width > 0
    }
    fn light(&self) -> bool {
        self.prefs[P::Theme] == 1 || self.prefs[P::Theme] == 2 && self.system_light
    }
    fn motion(&self) -> bool {
        self.prefs.on(P::Motion) && self.system_motion
    }
    fn glass(&self) -> bool {
        self.motion() && self.prefs[P::Motion] == 2
    }
    fn ms(&self, v: f64) -> f64 {
        if self.motion() {
            v * self.prefs[P::MotionTime] as f64 / 100.
        } else {
            0.
        }
    }
    fn accent(&self) -> u32 {
        settings::accent_color(self.prefs[P::Accent] as usize, self.light())
    }
    pub fn scale(&self, w: u32, h: u32, system: f32) -> f32 {
        let desired = system * (self.prefs[P::UiScale] as f32 / 100.);
        desired.min(w as f32 / 640.).min(h as f32 / 420.).max(0.1)
    }
    pub fn title(&self) -> String {
        let Some(item) = self.queue.current() else {
            return APP_NAME.into();
        };
        if !self.prefs.on(P::ShowExt) && !is_url(&item.path) {
            files::stem(&item.path).into()
        } else {
            item.name.clone()
        }
    }
    fn change(&mut self) {
        self.save_at = self.now + 650.;
        self.dirty = true
    }
    fn notify(&mut self, s: impl Into<String>) {
        self.message = s.into();
        self.message_end = self.now + 2300.;
        self.dirty = true;
    }
    fn osd(&mut self, s: impl Into<String>) {
        if self.prefs.on(P::Osd) {
            self.notify(s)
        }
    }
    pub fn save(&mut self) {
        if self.testing {
            return;
        }
        self.save_at = 0.;
        if self.prefs.on(P::RestoreQueue) {
            self.prefs.session = self
                .queue
                .items
                .iter()
                .filter(|x| !is_url(&x.path))
                .take(10000)
                .map(|x| x.path.clone())
                .collect();
        }
        if let Err(e) = self.prefs.save() {
            self.notify(e.to_string())
        }
        if self.keys_dirty {
            if let Err(e) = keys::save(&self.prefs.dir, &self.keys) {
                self.notify(e.to_string())
            } else {
                self.keys_dirty = false
            }
        }
    }
    pub fn finish(&mut self) {
        self.remember();
        self.save();
    }
    fn edit(&mut self, f: Field) -> &mut Input {
        &mut self.edits[f as usize]
    }
    fn value(&self, f: Field) -> &str {
        &self.edits[f as usize].text
    }
    fn scroll(&mut self, s: Scroll) -> &mut ScrollBar {
        &mut self.scrolls[s as usize]
    }
    fn root(&self, music: bool) -> PathBuf {
        self.prefs
            .directories
            .get(music as usize)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                if music {
                    self.location.music.clone()
                } else {
                    self.location.videos.clone()
                }
            })
    }
    fn combo(&self, key: A) -> String {
        keys::KEYS
            .iter()
            .position(|k| k.3 == key)
            .map(|i| keys::label(self.keys[i]))
            .unwrap_or_default()
    }
    fn focus_edit(&mut self, f: Field) {
        self.field = f;
        self.blink = self.now;
        self.focus = A::Edit(f);
        self.dirty = true
    }
}

impl App {
    pub fn reset_graphics(&mut self) {
        self.engine.gpu_available = false;
        if self.engine.output.direct() {
            self.retry_video();
        }
        self.preview = None;
        self.cache.clear();
        self.thumbs.cancel();
        self.dirty = true;
    }
    pub fn resize(&mut self, g: &mut G, w: u32, h: u32, dpi: f32) -> Result<()> {
        if w == 0 || h == 0 {
            return Ok(());
        }
        g.resize(
            w,
            h,
            if self.mini {
                dpi
            } else {
                self.scale(w, h, dpi)
            },
        )?;
        self.screen = g.area();
        self.view_motion.direct(1.);
        self.previous_view = None;
        self.hits.clear();
        self.choice = Choice::default();
        self.dirty = true;
        Ok(())
    }
    pub fn mode(&mut self, full: bool, mini: bool) {
        if mini {
            self.hide(true);
            self.side.open = false;
            self.side.expanded = false;
            self.side.motion.direct(0.);
        }
        self.full = full;
        self.mini = mini;
        self.bar_hidden = false;
        self.force_bars = false;
        self.bars.direct(1.);
        self.last_activity = self.now;
        self.dirty = true
    }
    pub fn caption_changed(&self) -> String {
        if self.queue.current().is_some() {
            format!("{}  -  {APP_NAME}", self.title())
        } else {
            APP_NAME.into()
        }
    }
    pub fn media_key(&mut self, cmd: u32) {
        match cmd {
            11 => self.advance(false, false),
            12 => self.advance(true, false),
            13 => self.stop(),
            14 => self.toggle_play(),
            46 => {
                if !self.playing() {
                    self.toggle_play()
                }
            }
            47 => self.pause(true),
            _ => {}
        }
    }
    pub fn verify_view(&self, stage: u8) -> bool {
        match stage {
            0 => self.active() && self.state.length > 0 && self.ready,
            1 => self.panel.panel == Panel::Menu && self.find(A::Browse(Purpose::Media)).valid(),
            2 => self.panel.panel == Panel::Browse && self.find(A::Edit(Field::Filter)).valid(),
            3 => self.panel.panel == Panel::Prefs && self.find(A::Prefs(Page::Glass)).valid(),
            4 => self.panel.panel == Panel::Queue && self.find(A::QueueItem(0)).valid(),
            5 => {
                self.panel.panel == Panel::Tracks(Kind::Sub)
                    && self.find(A::Browse(Purpose::Subtitle)).valid()
            }
            _ => self.panel.panel == Panel::None,
        }
    }
}
