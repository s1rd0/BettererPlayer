//! Folder discovery, playlists and the playback queue. Only the UI owns the queue.
use crate::settings::{P, Settings, tr, write_atomic};
use std::{
    cmp::Ordering,
    collections::{HashMap, VecDeque},
    fs,
    io::{self, Read},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering as Memory},
        mpsc,
    },
    thread,
};
use windows_sys::Win32::{
    Globalization::MultiByteToWideChar, Storage::FileSystem::*, UI::Shell::StrCmpLogicalW,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Other,
    Directory,
    Video,
    Sound,
    Subtitle,
    Playlist,
}
impl Kind {
    pub fn playable(self) -> bool {
        matches!(self, Self::Video | Self::Sound)
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Purpose {
    #[default]
    Media,
    Enqueue,
    Folder,
    Library,
    Subtitle,
    SubFolder,
    Audio,
    Playlist,
    SavePlaylist,
    SaveSnapshot,
    ConvertSource,
    ConvertDest,
    MediaRoot,
}
impl Purpose {
    pub fn saving(self) -> bool {
        matches!(
            self,
            Self::SavePlaylist | Self::SaveSnapshot | Self::ConvertDest
        )
    }
    pub fn folders(self) -> bool {
        matches!(
            self,
            Self::Folder | Self::Library | Self::SubFolder | Self::MediaRoot
        )
    }
    pub fn accepts(self, t: Kind) -> bool {
        if t == Kind::Directory {
            return true;
        }
        match self {
            x if x.folders() => false,
            Self::Subtitle => t == Kind::Subtitle,
            Self::Audio => t == Kind::Sound,
            Self::Playlist | Self::SavePlaylist => t == Kind::Playlist,
            Self::ConvertSource => t.playable(),
            Self::SaveSnapshot => false,
            _ => t.playable() || t == Kind::Playlist,
        }
    }
}
pub fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|x| x.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}
pub fn kind(path: impl AsRef<Path>) -> Kind {
    match extension(path.as_ref()).as_str() {
        "avi" | "mkv" | "m4v" | "mp4" | "mov" | "webm" | "ogv" | "mpeg" | "mpg" | "vob" | "ts"
        | "mts" | "m2ts" | "m2t" | "3gp" | "3g2" | "asf" | "wmv" | "flv" | "f4v" | "divx"
        | "mxf" | "mjpg" | "mjpeg" | "mpe" | "mpv" | "mp2v" | "m1v" | "m2v" | "rm" | "rmvb"
        | "h264" | "h265" | "hevc" | "av1" | "dv" | "ogm" | "iso" | "wtv" | "y4m" | "mks"
        | "264" | "265" => Kind::Video,
        "mp3" | "ogg" | "wav" | "aac" | "aif" | "aifc" | "aiff" | "m4a" | "m4b" | "m4p"
        | "flac" | "wma" | "opus" | "mpc" | "mp2" | "ac3" | "amr" | "ape" | "alac" | "dts"
        | "eac3" | "mka" | "oga" | "au" | "mid" | "midi" | "tak" | "tta" | "wv" | "w64" | "xm"
        | "mod" | "s3m" | "it" | "spx" | "caf" | "mpa" | "ra" | "dsf" | "dff" => Kind::Sound,
        "srt" | "ass" | "ssa" | "vtt" | "sub" | "idx" | "sbv" | "smi" | "sami" | "ttml" | "usf"
        | "aqt" | "jss" | "mpl" | "psb" | "rt" | "scc" | "stl" | "txt" | "sup" => Kind::Subtitle,
        "m3u" | "m3u8" | "pls" | "xspf" => Kind::Playlist,

        _ => Kind::Other,
    }
}
pub fn is_url(s: &str) -> bool {
    s.find("://").is_some_and(|i| i > 1)
}
pub fn stream_url(s: &str) -> bool {
    let Some((proto, rest)) = s.split_once("://") else {
        return false;
    };
    !rest.trim().is_empty()
        && !s.chars().any(char::is_control)
        && matches!(
            proto.to_ascii_lowercase().as_str(),
            "http" | "https" | "rtsp" | "rtmp" | "rtp" | "udp" | "mms" | "srt" | "ftp"
        )
}
pub fn disc_url(s: &str) -> bool {
    ["dvd:///", "bluray:///", "cdda:///"]
        .iter()
        .any(|a| s.starts_with(a))
}
pub fn display_name(path: &str) -> String {
    if disc_url(path) {
        return format!(
            "{}{}",
            tr("Disc "),
            path.split(":///").nth(1).unwrap_or_default()
        );
    }
    if is_url(path) {
        let after = path
            .split_once("://")
            .unwrap()
            .1
            .split(['?', '#'])
            .next()
            .unwrap_or_default();
        let host = after.split('/').next().unwrap_or_default();
        return after[host.rfind('@').map_or(0, |i| i + 1)..].to_string();
    }
    Path::new(path)
        .file_name()
        .map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned())
}
pub fn stem(s: &str) -> &str {
    Path::new(s)
        .file_stem()
        .and_then(|p| p.to_str())
        .unwrap_or(s)
}
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn natural(a: &[u16], b: &[u16]) -> Ordering {
    // Both names are created by wide() and terminated by a zero code unit.
    unsafe { StrCmpLogicalW(a.as_ptr(), b.as_ptr()).cmp(&0) }
}
pub fn drives(optical: bool) -> Vec<PathBuf> {
    let mask = unsafe { GetLogicalDrives() };
    (0..26)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| format!("{}:\\", (b'A' + i) as char))
        .filter(|d| {
            let ty = unsafe { GetDriveTypeW(wide(d).as_ptr()) };
            if optical {
                ty == 5
            } else {
                matches!(ty, 2 | 3 | 6)
            }
        })
        .map(PathBuf::from)
        .collect()
}
#[derive(Debug)]
pub struct Record {
    pub path: String,
    pub name: String,
    pub search: String,
    pub kind: Kind,
    pub size: u64,
    sort_key: Vec<u16>,
}
impl Record {
    pub fn new(path: String, kind: Kind, size: u64) -> Self {
        let name = display_name(&path);
        let search = name.to_lowercase();
        let sort_key = wide(&name);
        Self {
            path,
            name,
            search,
            kind,
            size,
            sort_key,
        }
    }
}
#[derive(Default, Debug)]
pub struct Listing {
    pub dir: PathBuf,
    pub purpose: Purpose,
    pub all: bool,
    pub recursive: bool,
    pub media_only: bool,
    pub files: Vec<Record>,
    pub error: String,
    pub limited: bool,
}
impl Listing {
    pub fn read(mut self, cancel: &impl Fn() -> bool) -> Self {
        if self.dir.as_os_str().is_empty() {
            for drive in drives(false) {
                self.files
                    .push(Record::new(drive.display().to_string(), Kind::Directory, 0));
            }
        } else {
            self.scan(&self.dir.clone(), 0, cancel);
            if !cancel() {
                self.files.sort_by(|a, b| {
                    (b.kind == Kind::Directory)
                        .cmp(&(a.kind == Kind::Directory))
                        .then_with(|| natural(&a.sort_key, &b.sort_key))
                });
            }
        }
        self
    }
    fn scan(&mut self, dir: &Path, depth: u8, cancel: &impl Fn() -> bool) {
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) => {
                if depth == 0 {
                    self.error = tr(if e.kind() == io::ErrorKind::PermissionDenied {
                        "Access to this folder was denied."
                    } else {
                        "Could not open this folder."
                    })
                    .into()
                }
                return;
            }
        };
        let limit = if self.recursive { 20000 } else { 30000 };
        for entry in entries {
            if cancel() || self.limited {
                return;
            }
            let Ok(entry) = entry else {
                if depth == 0 {
                    self.error = tr("Could not read this folder.").into()
                }
                continue;
            };
            let Ok(m) = entry.metadata() else { continue };
            let attr = m.file_attributes();
            if attr & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0 {
                continue;
            }
            let path = entry.path();
            let t = if attr & FILE_ATTRIBUTE_DIRECTORY != 0 {
                Kind::Directory
            } else {
                kind(&path)
            };
            if t == Kind::Directory
                && self.recursive
                && depth < 32
                && attr & FILE_ATTRIBUTE_REPARSE_POINT == 0
            {
                self.scan(&path, depth + 1, cancel);
            }
            if self.media_only && !t.playable() || !self.all && !self.purpose.accepts(t) {
                continue;
            }
            if self.files.len() >= limit {
                self.limited = true;
                return;
            }
            self.files
                .push(Record::new(path.display().to_string(), t, m.len()));
        }
    }
}
// Replacing a request invalidates pending and in-flight scans. A stalled network
// directory must not hold up the render thread or application shutdown.
pub struct Reader {
    request: mpsc::Sender<(u64, Listing)>,
    result: mpsc::Receiver<(u64, Listing)>,
    generation: Arc<AtomicU64>,
}
impl Default for Reader {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel::<(u64, Listing)>();
        let (reply, result) = mpsc::channel();
        let generation = Arc::new(AtomicU64::default());
        let id = generation.clone();
        thread::spawn(move || {
            while let Ok((n, task)) = rx.recv() {
                let cancelled = || id.load(Memory::Relaxed) != n;
                if cancelled() {
                    continue;
                }
                let list = task.read(&cancelled);
                if !cancelled() && reply.send((n, list)).is_err() {
                    break;
                }
            }
        });
        Self {
            request: tx,
            result,
            generation,
        }
    }
}
impl Reader {
    pub fn request(&self, task: Listing) {
        let id = self.generation.fetch_add(1, Memory::Relaxed) + 1;
        let _ = self.request.send((id, task));
    }
    pub fn cancel(&self) {
        self.generation.fetch_add(1, Memory::Relaxed);
    }
    pub fn poll(&self) -> Option<Listing> {
        self.result
            .try_iter()
            .find(|r| r.0 == self.generation.load(Memory::Relaxed))
            .map(|r| r.1)
    }
}
impl Drop for Reader {
    fn drop(&mut self) {
        self.cancel()
    }
}
pub fn decode_file_url(raw: &str) -> Option<String> {
    if !raw.get(..8)?.eq_ignore_ascii_case("file:///") {
        return None;
    }
    let s = &raw.as_bytes()[8..];
    if s.len() < 3 || !s[0].is_ascii_alphabetic() || s[1] != b':' || s[2] != b'/' {
        return None;
    }
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        let mut b = s[i];
        if b == b'%'
            && i + 2 < s.len()
            && let (Some(hi), Some(lo)) = (
                (s[i + 1] as char).to_digit(16),
                (s[i + 2] as char).to_digit(16),
            )
        {
            b = (hi * 16 + lo) as u8;
            i += 2;
        }
        if b.is_ascii_control() {
            return None;
        }
        out.push(if b == b'/' { b'\\' } else { b });
        i += 1;
    }
    String::from_utf8(out).ok()
}
#[cfg(test)]
fn file_url(path: &str) -> String {
    use std::fmt::Write as _;
    let mut s = String::from("file:///");
    for b in path.bytes() {
        match b {
            b'\\' => s.push('/'),
            b'-' | b'.' | b'_' | b'~' | b':' | b'/' => s.push(b as char),
            b if b.is_ascii_alphanumeric() => s.push(b as char),
            _ => {
                let _ = write!(s, "%{b:02X}");
            }
        }
    }
    s
}
fn decode_text(data: Vec<u8>) -> String {
    match String::from_utf8(data) {
        Ok(x) => x,
        Err(e) => {
            let bytes = e.into_bytes();
            let mut buf = vec![0; bytes.len()];
            let len = unsafe {
                MultiByteToWideChar(
                    0,
                    0,
                    bytes.as_ptr(),
                    bytes.len() as i32,
                    buf.as_mut_ptr(),
                    buf.len() as i32,
                )
            };
            String::from_utf16_lossy(&buf[..len as usize])
        }
    }
}
pub fn import(path: &Path) -> io::Result<Vec<String>> {
    let mut bytes = vec![];
    fs::File::open(path)?
        .take(8 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 8 * 1024 * 1024 {
        return Err(io::Error::other("Playlist is too large"));
    }
    Ok(parse_list(path, &decode_text(bytes)))
}
fn parse_list(path: &Path, text: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut add = |line: &str| {
        let s = line.trim().trim_matches('"');
        if s.is_empty()
            || s.len() > 32767
            || s.starts_with(['#', ':'])
            || s.chars().any(char::is_control)
            || result.len() >= 20000
        {
            return;
        }
        if stream_url(s) {
            result.push(s.into());
            return;
        }
        let decoded;
        let s = if let Some(local) = decode_file_url(s) {
            decoded = local;
            &decoded
        } else {
            s
        };
        if is_url(s) || s.starts_with(r"\\") || s.starts_with("//") {
            return;
        }
        let path = path.parent().unwrap_or(Path::new("")).join(s);
        if kind(&path).playable() {
            let p = std::path::absolute(&path).unwrap_or(path);
            result.push(p.display().to_string());
        }
    };
    let text = text.trim_start_matches('\u{feff}');
    let ext = extension(path);
    if ext == "xspf" {
        for piece in text.split("<location>").skip(1) {
            if let Some((entry, _)) = piece.split_once("</location>") {
                add(&entry
                    .replace("&quot;", "\"")
                    .replace("&apos;", "'")
                    .replace("&lt;", "<")
                    .replace("&gt;", ">")
                    .replace("&amp;", "&"));
            }
        }
    } else {
        for line in text.lines() {
            if ext == "pls" {
                if let Some((left, s)) = line.split_once('=')
                    && left
                        .get(..4)
                        .is_some_and(|n| n.eq_ignore_ascii_case("file"))
                {
                    add(s)
                }
            } else {
                add(line)
            }
        }
    }
    result
}
pub fn save(path: &Path, files: &[String], replace: bool) -> io::Result<()> {
    let mut text = String::from("#EXTM3U\r\n");
    for s in files
        .iter()
        .filter(|x| !x.is_empty() && !x.contains(['\r', '\n', '\0']))
    {
        text.push_str(s);
        text.push_str("\r\n");
    }
    if text == "#EXTM3U\r\n" {
        return Err(io::Error::other("Empty queue"));
    }
    write_atomic(path, text.as_bytes(), replace)
}

#[derive(Default, Debug, Clone)]
pub struct Item {
    pub path: String,
    pub name: String,
    pub kind: Kind,
    pub duration: i64,
    pub id: u64,
    pub marks: Vec<(i64, String)>,
    pub subtitles: Vec<String>,
    pub audio: Vec<String>,
    sort_key: Vec<u16>,
}
#[derive(Default)]
pub struct Queue {
    pub items: Vec<Item>,
    pub index: Option<usize>,
    pub total: i64,
    pub known: usize,
    next_id: u64,
    previous: VecDeque<u64>,
    bag: Vec<u64>,
}
impl Queue {
    pub fn current(&self) -> Option<&Item> {
        self.items.get(self.index?)
    }
    pub fn current_mut(&mut self) -> Option<&mut Item> {
        self.items.get_mut(self.index?)
    }
    pub fn id(&self) -> u64 {
        self.current().map_or(0, |i| i.id)
    }
    pub fn locate(&self, id: u64) -> Option<usize> {
        self.items.iter().position(|row| row.id == id)
    }
    pub fn set_duration(&mut self, i: usize, ms: i64) {
        if let Some(item) = self.items.get_mut(i) {
            if item.duration > 0 {
                self.total -= item.duration;
                self.known -= 1
            }
            item.duration = ms.clamp(0, 1_000_000_000_000);
            if item.duration > 0 {
                self.total += item.duration;
                self.known += 1
            }
        }
    }
    pub fn clear(&mut self) {
        *self = Self {
            next_id: self.next_id,
            ..Self::default()
        }
    }
    pub fn paths(&self) -> Vec<String> {
        self.items.iter().map(|x| x.path.clone()).collect()
    }
    pub fn add(&mut self, files: impl IntoIterator<Item = String>) -> usize {
        let at = self.items.len();
        for path in files.into_iter().filter(|x| !x.is_empty()).take(30000 - at) {
            self.next_id += 1;
            let name = display_name(&path);
            let sort_key = wide(&name);
            let kind = if is_url(&path) {
                Kind::Video
            } else {
                kind(&path)
            };
            self.items.push(Item {
                path,
                name,
                kind,
                sort_key,
                id: self.next_id,
                ..Item::default()
            });
        }
        self.bag.clear();
        at
    }
    pub fn erase(&mut self, i: usize) {
        if i >= self.items.len() {
            return;
        }
        self.set_duration(i, 0);
        self.items.remove(i);
        self.index = self
            .index
            .filter(|&active| active != i)
            .map(|active| active - usize::from(active > i));
        self.bag.clear();
    }
    pub fn reorder(&mut self, from: usize, to: usize) {
        if from.max(to) >= self.items.len() || from == to {
            return;
        }
        let active = self.id();
        let item = self.items.remove(from);
        self.items.insert(to, item);
        self.index = self.locate(active);
    }
    pub fn sort(&mut self, desc: bool) {
        let active = self.id();
        self.items.sort_by(|a, b| {
            let order = natural(&a.sort_key, &b.sort_key);
            if desc { order.reverse() } else { order }
        });
        self.index = self.locate(active);
    }
    pub fn reset_shuffle(&mut self) {
        self.previous.clear();
        self.bag.clear()
    }
    pub fn next(&mut self, back: bool, automatic: bool, s: &Settings) -> Option<usize> {
        let len = self.items.len();
        if len == 0 {
            return None;
        }
        let Some(active) = self.index else {
            return Some(0);
        };
        if automatic && s[P::Repeat] == 2 {
            return Some(active);
        }
        if automatic && s.on(P::StopLast) {
            return None;
        }
        if s.on(P::Shuffle) && len > 1 {
            if back {
                while let Some(prev) = self.previous.pop_back() {
                    if let Some(idx) = self.locate(prev) {
                        self.bag.push(self.id());
                        return Some(idx);
                    }
                }
                return Some(active);
            }
            let id = self.id();
            self.bag.retain(|&x| x != id);
            if self.bag.is_empty() {
                if automatic && !s.on(P::Repeat) && !self.previous.is_empty() {
                    return None;
                }
                self.bag
                    .extend(self.items.iter().map(|p| p.id).filter(|&x| x != id));
                fastrand::shuffle(&mut self.bag);
            }
            self.previous.push_back(id);
            if self.previous.len() > 1000 {
                self.previous.pop_front();
            }
            let id = self.bag.pop()?;
            return self.locate(id);
        }
        if back && active > 0 {
            return Some(active - 1);
        }
        if !back && active + 1 < len {
            return Some(active + 1);
        }
        if automatic && !s.on(P::Repeat) {
            return None;
        }
        Some(if back { len - 1 } else { 0 })
    }
    pub fn match_subtitles(&mut self, subs: &[String]) -> usize {
        let keys: Vec<_> = self
            .items
            .iter()
            .map(|f| {
                if is_url(&f.path) {
                    String::new()
                } else {
                    stem(&f.path).to_lowercase()
                }
            })
            .collect();
        let mut matches: HashMap<&str, Option<usize>> = keys
            .iter()
            .filter(|k| !k.is_empty())
            .map(|s| (s.as_str(), None))
            .collect();
        for (i, s) in subs.iter().enumerate() {
            let name = stem(s).to_lowercase();
            let parts = name
                .match_indices(['.', ' ', '_', '-'])
                .map(|(pos, _)| &name[..pos]);
            for k in std::iter::once(name.as_str()).chain(parts) {
                if let Some(entry) = matches.get_mut(k) {
                    entry.get_or_insert(i);
                }
            }
        }
        let mut count = 0;
        for (item, key) in self.items.iter_mut().zip(&keys) {
            if let Some(&Some(i)) = matches.get(key.as_str()) {
                if !item.subtitles.contains(&subs[i]) {
                    item.subtitles.push(subs[i].clone())
                }
                count += 1;
            }
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn playlists_are_data() {
        let base = Path::new(r"C:\Films\queue.m3u8");
        let s = parse_list(
            base,
            "\u{feff}#EXTM3U\nclip.mp4\n../A.WAV\n:no-video\nfile:///C:/%C5%81%C3%B3d%C5%BA%202.mp4\nvlc://quit\n\\\\other\\file.mp4\nfile:///C:/%0aevil.mp4\nhttps://xyz.example/x\n",
        );
        assert_eq!(
            s,
            [
                r"C:\Films\clip.mp4",
                r"C:\A.WAV",
                r"C:\Łódź 2.mp4",
                "https://xyz.example/x"
            ]
        );
        assert_eq!(
            parse_list(
                &base.with_extension("xspf"),
                "<location>one &amp; two.flac</location>"
            ),
            [r"C:\Films\one & two.flac"]
        );
        assert_eq!(
            parse_list(
                &base.with_extension("pls"),
                "[playlist]\nFile1=01.ogg\nTitle1=Foo\n"
            ),
            [r"C:\Films\01.ogg"]
        );
        assert_eq!(
            decode_file_url(&file_url(r"C:\A#Ł & %\test.ogg")).unwrap(),
            r"C:\A#Ł & %\test.ogg"
        );
        assert_eq!(
            display_name("https://test:abc@example.org/test?id=2"),
            "example.org/test"
        );
    }
    #[test]
    fn queue_identity_and_duration() {
        let mut q = Queue::default();
        q.add(["10.mp4", "2.mp4", "3.mp4", "3.mp4"].map(String::from));
        q.index = Some(3);
        let id = q.id();
        q.set_duration(3, 121);
        q.set_duration(3, 530);
        q.set_duration(1, 125);
        q.sort(false);
        assert_eq!(q.items[0].name, "2.mp4");
        q.reorder(2, 0);
        assert_eq!(q.id(), id);
        assert_eq!(q.total, 655);
        q.erase(1);
        assert_eq!(q.known, 1);
        assert_eq!(q.total, 530);
        assert_eq!(q.match_subtitles(&["3.pl.srt".into(), "100.srt".into()]), 2);
        let mut s = Settings::default();
        s.toggle(P::Shuffle);
        let mut seen = vec![q.id()];
        while let Some(idx) = q.next(false, true, &s) {
            q.index = Some(idx);
            assert!(!seen.contains(&q.id()));
            seen.push(q.id())
        }
        assert_eq!(seen.len(), 3);
        s.set(P::Repeat, 2);
        assert_eq!(q.next(false, true, &s), q.index);
        q.clear();
        assert!(q.current().is_none());
        assert_eq!(q.total, 0)
    }
}
