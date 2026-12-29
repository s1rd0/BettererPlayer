//! Settings shared by the Windows builds. Values retain the 1.1 file format.
use crate::files::is_url;
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    ops::Index,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

#[path = "../locales/pl.rs"]
mod pl;
static POLISH: AtomicBool = AtomicBool::new(false);

pub fn language(setting: i32) {
    // Primary language ID occupies the low 10 bits of LANGID.
    let polish =
        setting == 2 || (setting == 0 && (unsafe { GetUserDefaultUILanguage() } & 0x3ff) == 21);
    POLISH.store(polish, Ordering::Relaxed);
}
#[inline]
pub fn tr(text: &str) -> &str {
    if POLISH.load(Ordering::Relaxed) {
        pl::lookup(text)
    } else {
        text
    }
}

pub const ACCENTS: [u32; 11] = [
    0x53b9ff, 0xeb513a, 0xe7b327, 0x2cab54, 0x1ba6bf, 0x4284f4, 0x9751e9, 0xec5099, 0xc0c0c0,
    0xd37918, 0x49dac6,
];

pub fn accent_color(index: usize, light: bool) -> u32 {
    if light && index == 0 {
        0x005cb5
    } else {
        ACCENTS[index]
    }
}

pub const COLORS: [i32; 5] = [0xffffff, 0xffff80, 0x80eaff, 0xb4ffb4, 0xffccb0];
pub const LANGUAGES: [&str; 5] = [
    "",
    "pol,pl,polish",
    "eng,en,english",
    "deu,ger,de",
    "fra,fre,fr",
];
pub const ENCODINGS: [&str; 4] = ["", "UTF-8", "Windows-1250", "ISO-8859-2"];

macro_rules! preferences {
    ($($p:ident => ($key:literal,$default:expr,$min:expr,$max:expr)),+ $(,)?)=>{
        #[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
        #[repr(usize)]
        pub enum P { $($p),+ }
        impl P{
            pub const ALL:&'static[Self]=&[$(Self::$p),+];
            pub const fn spec(self)->(&'static str,i32,i32,i32){
                match self {$(Self::$p=>($key,$default,$min,$max)),+}
            }
            pub const fn range(self)->(i32,i32){let (_,_,lo,hi)=self.spec();(lo,hi)}
        }
        impl Default for Settings {
            fn default()->Self {Self{values:[$($default),+],eq:[0;10],favorites:vec![],recent:vec![],
                session:vec![],directories:vec![],resume:BTreeMap::new(),dir:PathBuf::new()}}
        }
    }
}

preferences! {
    Volume => ("volume", 80, 0, 200),
    Boost => ("boost", 0, 0, 1),
    Mute => ("mute", 0, 0, 1),
    RememberVolume => ("rememberVolume", 1, 0, 1),
    StartVolume => ("startVolume", 80, 0, 100),
    Motion => ("motion", 2, 0, 2),
    GlassPower => ("glassPower", 100, 10, 160),
    MotionTime => ("motionTime", 100, 40, 200),
    Sheen => ("sheen", 1, 0, 1),
    Accent => ("accent", 0, 0, 10),
    TextIcon => ("textIcon", 0, 0, 1),
    Theme => ("theme", 0, 0, 2),
    Profile => ("profile", 0, 0, 3),
    Rotate => ("rotate", 0, 0, 3),
    Flip => ("flip", 0, 0, 2),
    Zoom => ("zoom", 100, 50, 300),
    TimelinePreview => ("timelinePreview", 1, 0, 1),
    Contrast => ("contrast", 0, 0, 1),
    Hints => ("hints", 1, 0, 1),
    Osd => ("osd", 1, 0, 1),
    HideTime => ("hideTime", 25, 5, 80),
    UiScale => ("uiScale", 100, 80, 150),
    AlwaysTop => ("alwaysTop", 0, 0, 1),
    FullStart => ("fullStart", 0, 0, 1),
    PauseMin => ("pauseMin", 1, 0, 1),
    ClickPause => ("clickPause", 1, 0, 1),
    IdleBars => ("idleBars", 0, 0, 1),
    Recent => ("recent", 0, 0, 1),
    Resume => ("resume", 0, 0, 1),
    RestoreQueue => ("restoreQueue", 0, 0, 1),
    RememberSize => ("rememberSize", 1, 0, 1),
    HistorySize => ("historySize", 25, 5, 100),
    Autoplay => ("autoplay", 1, 0, 1),
    Repeat => ("repeat", 0, 0, 2),
    Shuffle => ("shuffle", 0, 0, 1),
    StopLast => ("stopLast", 0, 0, 1),
    Speed => ("speed", 100, 25, 400),
    Skip => ("skip", 10, 1, 120),
    Wheel => ("wheel", 1, 0, 2),
    VolumeStep => ("volumeStep", 5, 1, 20),
    Shortcuts => ("shortcuts", 1, 0, 1),
    DblFull => ("dblFull", 1, 0, 1),
    WheelInvert => ("wheelInvert", 0, 0, 1),
    Fit => ("fit", 0, 0, 4),
    Bright => ("bright", 100, 0, 200),
    ContrastVideo => ("contrastVideo", 100, 0, 200),
    Saturation => ("saturation", 100, 0, 300),
    Gamma => ("gamma", 100, 20, 300),
    Deinterlace => ("deinterlace", 0, 0, 1),
    AudioDelay => ("audioDelay", 0, -10000, 10000),
    AudioLang => ("audioLang", 0, 0, 4),
    SoundChannel => ("soundChannel", 0, 0, 4),
    EqOn => ("eqOn", 0, 0, 1),
    EqGain => ("eqGain", 0, -200, 200),
    SubDelay => ("subDelay", 0, -10000, 10000),
    SubAuto => ("subAuto", 1, 0, 1),
    SubLang => ("subLang", 0, 0, 4),
    SubSize => ("subSize", 2, 0, 4),
    SubOpacity => ("subOpacity", 100, 15, 100),
    SubColor => ("subColor", 0, 0, 4),
    SubOutline => ("subOutline", 2, 0, 3),
    SubBack => ("subBack", 0, 0, 100),
    SubBold => ("subBold", 0, 0, 1),
    SubPosition => ("subPosition", 0, 0, 200),
    SubEncoding => ("subEncoding", 0, 0, 3),
    NetworkCache => ("networkCache", 1000, 100, 10000),
    FileCache => ("fileCache", 300, 50, 5000),
    GpuVideo => ("gpuVideo", 1, 0, 1),
    HwDecode => ("hwDecode", 0, 0, 1),
    DropLate => ("dropLate", 1, 0, 1),
    AllowNetwork => ("allowNetwork", 1, 0, 1),
    SubFolders => ("subFolders", 0, 0, 1),
    Thumbnails => ("thumbnails", 1, 0, 1),
    QueueNumbers => ("queueNumbers", 0, 0, 1),
    SideRight => ("sideRight", 0, 0, 1),
    ShowExt => ("showExt", 1, 0, 1),
    Remaining => ("remaining", 0, 0, 1),
    Welcome => ("welcome", 0, 0, 1),
    WinW => ("winW", 1280, 640, 8192),
    WinH => ("winH", 720, 420, 4320),
    Maximize => ("maximize", 0, 0, 1),
    SubEnabled => ("subEnabled", 1, 0, 1),
    Language => ("language", 0, 0, 2),
}

#[derive(Clone, Debug)]
pub struct Settings {
    values: [i32; P::ALL.len()],
    pub eq: [i32; 10],
    pub favorites: Vec<String>,
    pub recent: Vec<String>,
    pub session: Vec<String>,
    pub directories: Vec<String>,
    pub resume: BTreeMap<String, i64>,
    pub dir: PathBuf,
}

impl Index<P> for Settings {
    type Output = i32;
    fn index(&self, p: P) -> &i32 {
        &self.values[p as usize]
    }
}

impl Settings {
    // Copy only the fixed-size options. A volume change must not clone the library.
    pub fn playback(&self) -> Box<Self> {
        Box::new(Self {
            values: self.values,
            eq: self.eq,
            ..Self::default()
        })
    }
    pub fn on(&self, p: P) -> bool {
        self[p] != 0
    }
    pub fn set(&mut self, p: P, value: i32) {
        let (lo, hi) = p.range();
        self.values[p as usize] = value.clamp(lo, hi);
    }
    #[cfg(test)]
    pub fn toggle(&mut self, p: P) {
        self.set(p, i32::from(!self.on(p)))
    }
    pub fn reset(&mut self) {
        self.values = Self::default().values;
        self.eq = [0; 10];
        self.set(P::Welcome, 1);
        self.normalize();
    }
    pub fn normalize(&mut self) {
        if !self.on(P::Boost) {
            self.set(P::Volume, self[P::Volume].min(100))
        }
        if !self.on(P::Recent) {
            self.recent.clear()
        }
        if !self.on(P::Resume) {
            self.resume.clear()
        }
        if !self.on(P::RestoreQueue) {
            self.session.clear()
        }
        self.recent.truncate(self[P::HistorySize] as usize);
    }
    pub fn remember(&mut self, path: &str) {
        if self.on(P::Recent) && local(path) {
            let folded = path.to_lowercase();
            self.recent.retain(|p| p.to_lowercase() != folded);
            self.recent.insert(0, path.to_owned());
            self.normalize();
        }
    }
    pub fn load(dir: PathBuf) -> Self {
        let mut s = Self {
            dir,
            ..Self::default()
        };
        if let Some(text) = read_small(&s.dir.join("settings.txt")) {
            for line in text.lines().filter(|l| l.len() < 65536) {
                let Some((name, v)) = line.split_once('=') else {
                    continue;
                };
                if v.is_empty() {
                    continue;
                }
                match name {
                    "fav" | "dir" | "queue" | "recentFile" if local(v) => {
                        let list = match name {
                            "fav" => &mut s.favorites,
                            "dir" => &mut s.directories,
                            "queue" => &mut s.session,
                            _ => &mut s.recent,
                        };
                        if list.len() < 10000 {
                            list.push(v.to_string());
                        }
                    }
                    "time" if s.resume.len() < 500 => {
                        if let Some((ms, file)) = v.split_once('|')
                            && local(file)
                            && let Ok(n) = ms.parse::<i64>()
                            && n >= 0
                        {
                            s.resume.insert(file.to_owned(), n);
                        }
                    }
                    "eq" => {
                        for (target, n) in s.eq.iter_mut().zip(v.split_whitespace()) {
                            *target = n.parse::<i32>().unwrap_or(0).clamp(-200, 200);
                        }
                    }
                    _ => {
                        if let Some(&p) = P::ALL.iter().find(|p| p.spec().0 == name)
                            && let Ok(n) = v.parse()
                        {
                            s.set(p, n)
                        }
                    }
                }
            }
        }
        s.normalize();
        if !s.on(P::RememberVolume) {
            s.set(P::Volume, s[P::StartVolume]);
            s.set(P::Mute, 0);
        }
        s
    }
    pub fn save(&mut self) -> io::Result<()> {
        use std::fmt::Write as _;
        self.normalize();
        fs::create_dir_all(&self.dir)?;
        let mut out = String::from("# Betterer Player 1\n");
        for &p in P::ALL {
            let _ = writeln!(out, "{}={}", p.spec().0, self[p]);
        }
        out.push_str("eq=");
        for value in self.eq {
            let _ = write!(out, "{value} ");
        }
        out.push('\n');
        for (name, values) in [
            ("fav", &self.favorites),
            ("dir", &self.directories),
            ("queue", &self.session),
            ("recentFile", &self.recent),
        ] {
            for path in values.iter().filter(|s| local(s)) {
                let _ = writeln!(out, "{name}={path}");
            }
        }
        for (path, time) in &self.resume {
            if local(path) && !path.contains('|') {
                let _ = writeln!(out, "time={time}|{path}");
            }
        }
        write_atomic(&self.dir.join("settings.txt"), out.as_bytes(), true)
    }
}
fn local(v: &str) -> bool {
    !v.contains(['\n', '\r', '\0']) && !is_url(v) && Path::new(v).is_absolute()
}
pub fn read_small(path: &Path) -> Option<String> {
    use std::io::Read;
    let f = fs::File::open(path).ok()?;
    let mut s = String::new();
    f.take(8 * 1024 * 1024 + 1).read_to_string(&mut s).ok()?;
    (s.len() <= 8 * 1024 * 1024).then_some(s)
}
pub fn write_atomic(path: &Path, bytes: &[u8], replace: bool) -> io::Result<()> {
    let temp = path.with_file_name(format!(".bp-{:016x}.tmp", fastrand::u64(..)));
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temp)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        if replace {
            fs::rename(&temp, path)
        } else {
            rename_new(&temp, path)
        }
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
// std::fs::rename replaces an existing destination on Windows.
pub fn rename_new(old: &Path, new: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let (a, b) = (wide(old), wide(new));
    if unsafe { windows_sys::Win32::Storage::FileSystem::MoveFileW(a.as_ptr(), b.as_ptr()) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_roundtrip_and_privacy() {
        let dir = std::env::temp_dir().join(format!("bp-profile-{}", fastrand::u64(..)));
        let mut p = Settings::load(dir.clone());
        p.set(P::Speed, 999);
        p.set(P::Language, 2);
        p.set(P::TextIcon, 1);
        p.set(P::Recent, 1);
        p.set(P::Resume, 1);
        p.set(P::RestoreQueue, 1);
        p.eq[8] = -42;
        let file = dir.join("Północ.mp4").to_string_lossy().to_string();
        p.remember(&file);
        p.remember("https://invalid.example/query");
        p.session = vec![file.clone(), "https://invalid.example/query".into()];
        p.resume.insert(file.clone(), 1250);
        p.save().unwrap();
        let mut restored = Settings::load(dir.clone());
        assert_eq!(restored[P::Speed], 400);
        assert_eq!(restored[P::Language], 2);
        assert!(restored.on(P::TextIcon));
        assert_eq!(restored.eq[8], -42);
        assert_eq!(restored.recent, vec![file.clone()]);
        assert_eq!(restored.session, vec![file.clone()]);
        assert_eq!(restored.resume[&file], 1250);
        restored.reset();
        assert!(!restored.on(P::TextIcon));
        restored.save().unwrap();
        assert!(
            !fs::read_to_string(dir.join("settings.txt"))
                .unwrap()
                .contains(&file)
        );
        fs::remove_file(dir.join("settings.txt")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
