use crate::{
    engine::Kind,
    files::{Listing, Purpose, Reader, Record},
    render::{Bitmap, Motion, Rect},
    settings::P,
};
use std::{collections::BTreeSet, path::PathBuf};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    #[default]
    None,
    Menu,
    Tracks(Kind),
    Quick,
    Queue,
    Prefs,
    Browse,
    Network,
    Info,
    About,
    Help,
    Onboard,
    Confirm,
    Jump,
    Disc,
    Match,
    Convert,
    Capture,
    Playlist,
}
impl Panel {
    pub fn popover(self) -> bool {
        matches!(
            self,
            Self::Menu | Self::Tracks(_) | Self::Quick | Self::Queue
        )
    }
    pub fn modal(self) -> bool {
        self != Self::None && !self.popover()
    }
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Nav {
    #[default]
    Home,
    Videos,
    Music,
    Streams,
    Lists,
    Recent,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Page {
    #[default]
    General,
    Interface,
    Glass,
    Privacy,
    Controls,
    Playback,
    Video,
    Sound,
    Subs,
    Library,
    Network,
    Performance,
    Tools,
    About,
}
impl Page {
    pub const ALL: [Self; 14] = [
        Self::General,
        Self::Interface,
        Self::Glass,
        Self::Privacy,
        Self::Controls,
        Self::Playback,
        Self::Video,
        Self::Sound,
        Self::Subs,
        Self::Library,
        Self::Network,
        Self::Performance,
        Self::Tools,
        Self::About,
    ];
    pub fn title(self) -> &'static str {
        [
            "General",
            "Interface",
            "ShockGlass",
            "Privacy",
            "Controls",
            "Playback",
            "Video",
            "Audio",
            "Subtitles",
            "Library",
            "Network",
            "Performance",
            "Tools",
            "About",
        ][self as usize]
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Scroll {
    Side,
    Content,
    Left,
    Popup,
    Choice,
    Places,
    Count,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Field {
    #[default]
    None,
    Path,
    Filter,
    Name,
    Url,
    StreamTitle,
    PrefSearch,
    SideSearch,
    HelpSearch,
    Jump,
    MarkName,
    PlaylistName,
    CaptureDevice,
    CaptureMic,
    Count,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowOp {
    Minimize,
    Maximize,
    Fullscreen,
    Close,
    Top(bool),
    Mini,
    Redraw,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    ShowTime,
    ToggleControls,
    JumpBack,
    JumpForward,
    BackSmall,
    ForwardSmall,
    BackLarge,
    ForwardLarge,
    Slower,
    Faster,
    NormalSpeed,
    FrameStep,
    Louder,
    Quieter,
    TrackAudio,
    TrackSub,
    SubOff,
    AdvanceSub,
    DelaySub,
    AdvanceAudio,
    DelayAudio,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reset {
    All,
    Appearance,
    History,
    Favorites,
    Audio,
    Video,
    Subs,
    Queue,
    Marks,
    Keys,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Action {
    #[default]
    None,
    Block,
    Video,
    Window(WindowOp),
    Shortcut(Shortcut),
    Show(Panel, usize),
    Close,
    Back,
    Sidebar,
    Prev,
    Play,
    Stop,
    Next,
    Seek,
    Mute,
    Volume,
    Tab(usize),
    Toggle(P),
    Slider(P, i32),
    Adjust(P, i32),
    Choose(P),
    Value(P, i32),
    Prefs(Page),
    Scroll(Scroll),
    Edit(Field),
    Clear(Field),
    Browse(Purpose),
    Parent,
    Dir(i32),
    Place(usize),
    Crumb(usize),
    File(usize),
    Accept,
    AllFiles,
    Stream,
    DiscMode(usize),
    DiscDrive(usize),
    DiscStart,
    Recent,
    OpenRecent(usize),
    Welcome(usize),
    Skip,
    TestGlass,
    SetTrack(Kind, i32),
    Output(usize),
    RefreshDevices,
    QueueItem(usize),
    Remove(usize),
    Drag(usize),
    Sort,
    Mark(usize),
    AddMark,
    RemoveMark(usize),
    Chapter(usize),
    Favorite(usize),
    SideNav(Nav),
    SideItem(usize),
    SideRemove(usize),
    SideMore(usize),
    SideAdd,
    SideExpand,
    SideHistory(i32),
    SideView,
    SideSort,
    SideSearch,
    MiniClose,
    MiniSeek,
    Confirm,
    Reset(Reset),
    Snapshot,
    Preset,
    ChoosePreset(usize),
    EqBand(usize),
    JumpTo,
    Format(u8),
    Export,
    CancelExport,
    CaptureStart,
    CreatePlaylist,
    RemovePlaylist(usize),
    EditKey(usize),
    Reload,
    StartMatch,
    ApproveMatch,
    Match(usize),
    IntervalA,
    IntervalB,
    IntervalClear,
    SetSleep(i32),
    ChooseSleep,
    SetRoot(usize),
    Enqueue(usize),
    Navigate(u32),
    Title(i32),
}
pub use Action as A;
#[derive(Clone, Default)]
pub struct Hit {
    pub b: Rect,
    pub key: A,
    pub hint: String,
    pub keyboard: bool,
}
#[derive(Clone, Default)]
pub struct Choice {
    pub anchor: Rect,
    pub bounds: Rect,
    pub options: Vec<(String, A, bool)>,
    pub current: usize,
    pub beside: bool,
    pub motion: Motion,
}
#[derive(Default)]
pub struct Prompt {
    pub title: String,
    pub message: String,
    pub accept: String,
    pub action: A,
    pub parent: Panel,
    pub tab: usize,
}
#[derive(Default, Clone, Copy)]
pub struct Popup {
    pub panel: Panel,
    pub tab: usize,
    pub queue_from: f32,
    pub queue_scroll: [f32; 3],
    pub anchor: Rect,
    pub bounds: Rect,
    pub motion: Motion,
    pub closing: bool,
}
#[derive(Default, Clone, Copy)]
pub struct ScrollBar {
    pub area: Rect,
    pub bar: Rect,
    pub pos: f32,
    pub limit: f32,
}
impl ScrollBar {
    pub fn set(&mut self, v: f32) {
        self.pos = v.clamp(0., self.limit)
    }
    pub fn reveal(&mut self, y: f32, h: f32) {
        if y < self.pos {
            self.set(y)
        } else if y + h > self.pos + self.area.h {
            self.set(y + h - self.area.h)
        }
    }
}
#[derive(Default)]
pub struct Input {
    pub text: String,
    pub cursor: usize,
    pub anchor: usize,
    pub offset: f32,
}
impl Input {
    pub fn assign(&mut self, s: impl Into<String>, select: bool) {
        self.text = s.into();
        self.cursor = self.text.len();
        self.anchor = if select { 0 } else { self.cursor };
        self.offset = 0.;
    }
    pub fn range(&self) -> std::ops::Range<usize> {
        self.cursor.min(self.anchor)..self.cursor.max(self.anchor)
    }
    pub fn move_to(&mut self, index: usize, shift: bool) {
        self.cursor = index.min(self.text.len());
        while !self.text.is_char_boundary(self.cursor) {
            self.cursor -= 1
        }
        if !shift {
            self.anchor = self.cursor;
        }
    }
    pub fn replace(&mut self, s: &str) {
        self.replace_text(s, false);
    }
    pub fn replace_text(&mut self, s: &str, multi: bool) {
        let range = self.range();
        let insert: String = s
            .chars()
            .filter(|c| !c.is_control() || multi && *c == '\n')
            .take(32760)
            .collect();
        if self.text.len() - range.len() + insert.len() > 65536 {
            return;
        }
        let at = range.start + insert.len();
        self.text.replace_range(range, &insert);
        self.move_to(at, false);
    }
    pub fn step(&self, right: bool, word: bool) -> usize {
        let mut i = self.cursor;
        if right {
            if word {
                for ch in self.text[i..].chars().take_while(|c| !c.is_whitespace()) {
                    i += ch.len_utf8();
                }
                for ch in self.text[i..].chars().take_while(|c| c.is_whitespace()) {
                    i += ch.len_utf8();
                }
            } else if let Some(ch) = self.text[i..].chars().next() {
                i += ch.len_utf8()
            }
        } else if word {
            for ch in self.text[..i]
                .chars()
                .rev()
                .take_while(|c| c.is_whitespace())
            {
                i -= ch.len_utf8()
            }
            for ch in self.text[..i]
                .chars()
                .rev()
                .take_while(|c| !c.is_whitespace())
            {
                i -= ch.len_utf8()
            }
        } else if let Some(ch) = self.text[..i].chars().next_back() {
            i -= ch.len_utf8()
        }
        i
    }
}
#[derive(Default)]
pub struct Browser {
    pub purpose: Purpose,
    pub directory: PathBuf,
    pub places: Vec<(String, PathBuf)>,
    pub trail: Vec<(String, PathBuf)>,
    pub history: Vec<PathBuf>,
    pub point: usize,
    pub cursor: Option<usize>,
    pub anchor: Option<usize>,
    pub selected: BTreeSet<usize>,
    pub files: Vec<Record>,
    pub visible: Vec<usize>,
    pub error: String,
    pub pending: bool,
    pub all: bool,
    pub reader: Reader,
    pub overwrite: Option<PathBuf>,
    pub root: usize,
}
impl Browser {
    pub fn filter(&mut self, query: &str) {
        self.selected.clear();
        self.anchor = None;
        self.cursor = None;
        self.visible.clear();
        let needle = query.trim().to_lowercase();
        self.visible.extend(
            self.files
                .iter()
                .enumerate()
                .filter(|(_, r)| needle.is_empty() || r.search.contains(&needle))
                .map(|(i, _)| i),
        );
    }
    pub fn select(&mut self, i: usize, ctrl: bool, shift: bool) {
        if i >= self.visible.len() {
            return;
        }
        let multi = matches!(
            self.purpose,
            Purpose::Media | Purpose::Enqueue | Purpose::Subtitle
        );
        if !ctrl || !multi {
            self.selected.clear()
        }
        if multi
            && shift
            && let Some(from) = self.anchor
        {
            self.selected.extend(from.min(i)..=from.max(i));
        } else {
            if !self.selected.insert(i) {
                self.selected.remove(&i);
            }
            self.anchor = Some(i);
        }
        self.cursor = Some(i)
    }
    pub fn navigate(&mut self, dir: PathBuf, add: bool) {
        self.trail.clear();
        for p in dir.ancestors().take(12) {
            if let Some(place) = self.places.iter().find(|(_, d)| d == p) {
                self.trail.push(place.clone());
                break;
            }
            self.trail.push((
                p.file_name()
                    .unwrap_or(p.as_os_str())
                    .to_string_lossy()
                    .to_string(),
                p.to_owned(),
            ));
        }
        self.trail.reverse();
        if add && self.history.get(self.point) != Some(&dir) {
            self.history.truncate(self.point + 1);
            self.history.push(dir.clone());
            self.point = self.history.len() - 1;
        }
        self.directory = dir.clone();
        self.pending = true;
        self.files.clear();
        self.error.clear();
        self.filter("");
        self.reader.request(Listing {
            dir,
            purpose: self.purpose,
            all: self.all,
            ..Listing::default()
        });
    }
}
#[derive(Default)]
pub struct Thumb {
    pub bitmap: Option<Bitmap>,
    pub duration: i64,
    pub asked: bool,
    pub image: bool,
    pub used: f64,
}
#[derive(Default)]
pub struct Side {
    pub open: bool,
    pub expanded: bool,
    pub grid: bool,
    pub desc: bool,
    pub search: bool,
    pub motion: Motion,
    pub nav: Nav,
    pub files: Vec<String>,
    pub visible: Vec<usize>,
    pub history: Vec<Nav>,
    pub point: usize,
    pub streams: Vec<String>,
    pub busy: bool,
    pub reader: Reader,
    pub cursor: usize,
    pub directory: PathBuf,
    pub columns: usize,
    pub row_height: f32,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ViewChange {
    Expand,
    Layout,
    Navigate,
}
pub struct Location {
    pub pictures: PathBuf,
    pub videos: PathBuf,
    pub music: PathBuf,
    pub places: Vec<(String, PathBuf)>,
}
#[derive(Default)]
pub struct Transfer {
    pub reader: Reader,
    pub purpose: Option<Purpose>,
    pub matches: Vec<(usize, String, bool)>,
    pub path: PathBuf,
}
#[derive(Default)]
pub struct Conversion {
    pub source: PathBuf,
    pub output: PathBuf,
    pub format: u8,
    pub active: Option<crate::engine::Conversion>,
    pub status: String,
}
#[derive(Clone, Copy, Default)]
pub struct Modifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}
impl Modifiers {
    pub fn packed(self, key: u16) -> u16 {
        key | (u16::from(self.ctrl) * 256)
            | (u16::from(self.shift) * 512)
            | (u16::from(self.alt) * 1024)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edit_unicode() {
        let mut field = Input::default();
        field.assign("one Łódź 🚀", false);
        field.move_to(field.step(false, false), true);
        field.replace("ź");
        assert_eq!(field.text, "one Łódź ź");
        field.move_to(field.step(false, true), false);
        field.move_to(field.step(false, true), true);
        field.replace("Śląsk ");
        assert_eq!(field.text, "one Śląsk ź");
    }
}
