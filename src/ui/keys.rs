//! Stable shortcut order preserves the 1.1 keys.txt indices.
use super::{A, P, Page, Panel, Purpose, Shortcut, WindowOp, tr};
use crate::settings::{read_small, write_atomic};
use std::path::Path;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

pub const KEYS: &[(&str, &str, u16, A)] = &[
    (
        "Basics",
        "Open file",
        b'O' as u16 | 256,
        A::Browse(Purpose::Media),
    ),
    (
        "Basics",
        "Open folder",
        b'F' as u16 | 256,
        A::Browse(Purpose::Folder),
    ),
    (
        "Basics",
        "Open stream",
        b'N' as u16 | 256,
        A::Show(Panel::Network, 0),
    ),
    (
        "Basics",
        "Open disc",
        b'D' as u16 | 256,
        A::Show(Panel::Disc, 0),
    ),
    (
        "Basics",
        "Capture device",
        b'C' as u16 | 256,
        A::Show(Panel::Capture, 0),
    ),
    (
        "Basics",
        "Convert",
        b'R' as u16 | 256,
        A::Show(Panel::Convert, 0),
    ),
    (
        "Basics",
        "Full screen",
        b'F' as u16,
        A::Window(WindowOp::Fullscreen),
    ),
    (
        "Basics",
        "Playback time",
        b'T' as u16,
        A::Shortcut(Shortcut::ShowTime),
    ),
    (
        "Basics",
        "Show controls in full screen",
        b'I' as u16,
        A::Shortcut(Shortcut::ToggleControls),
    ),
    ("Playback", "Play or pause", VK_SPACE, A::Play),
    ("Playback", "Stop", b'S' as u16, A::Stop),
    ("Playback", "Next file", b'N' as u16, A::Next),
    ("Playback", "Previous file", b'P' as u16, A::Prev),
    (
        "Playback",
        "Jump to time",
        b'T' as u16 | 256,
        A::Show(Panel::Jump, 0),
    ),
    (
        "Playback",
        "Seek backward",
        VK_LEFT,
        A::Shortcut(Shortcut::JumpBack),
    ),
    (
        "Playback",
        "Seek forward",
        VK_RIGHT,
        A::Shortcut(Shortcut::JumpForward),
    ),
    (
        "Playback",
        "Back 3 seconds",
        VK_LEFT | 512,
        A::Shortcut(Shortcut::BackSmall),
    ),
    (
        "Playback",
        "Forward 3 seconds",
        VK_RIGHT | 512,
        A::Shortcut(Shortcut::ForwardSmall),
    ),
    (
        "Playback",
        "Back 1 minute",
        VK_LEFT | 256,
        A::Shortcut(Shortcut::BackLarge),
    ),
    (
        "Playback",
        "Forward 1 minute",
        VK_RIGHT | 256,
        A::Shortcut(Shortcut::ForwardLarge),
    ),
    (
        "Playback",
        "Slower",
        VK_OEM_MINUS,
        A::Shortcut(Shortcut::Slower),
    ),
    (
        "Playback",
        "Faster",
        VK_OEM_PLUS,
        A::Shortcut(Shortcut::Faster),
    ),
    (
        "Playback",
        "Normal speed",
        VK_OEM_PLUS | 256,
        A::Shortcut(Shortcut::NormalSpeed),
    ),
    (
        "Playback",
        "Next frame",
        b'E' as u16,
        A::Shortcut(Shortcut::FrameStep),
    ),
    (
        "Playback",
        "Add bookmark",
        b'B' as u16 | 256 | 512,
        A::AddMark,
    ),
    (
        "Playback",
        "Loop start A",
        b'A' as u16 | 256 | 512,
        A::IntervalA,
    ),
    (
        "Playback",
        "Loop end B",
        b'D' as u16 | 256 | 512,
        A::IntervalB,
    ),
    (
        "Playback",
        "Clear A-B loop",
        b'X' as u16 | 256 | 512,
        A::IntervalClear,
    ),
    (
        "Video and audio",
        "Volume up",
        VK_UP,
        A::Shortcut(Shortcut::Louder),
    ),
    (
        "Video and audio",
        "Volume down",
        VK_DOWN,
        A::Shortcut(Shortcut::Quieter),
    ),
    ("Video and audio", "Mute", b'M' as u16, A::Mute),
    (
        "Video and audio",
        "Switch audio track",
        b'B' as u16,
        A::Shortcut(Shortcut::TrackAudio),
    ),
    (
        "Video and audio",
        "Next subtitle track",
        b'V' as u16,
        A::Shortcut(Shortcut::TrackSub),
    ),
    (
        "Video and audio",
        "Toggle subtitles",
        b'V' as u16 | 512,
        A::Shortcut(Shortcut::SubOff),
    ),
    (
        "Video and audio",
        "Open subtitle file",
        b'V' as u16 | 256,
        A::Browse(Purpose::Subtitle),
    ),
    (
        "Video and audio",
        "Show subtitles 50 ms earlier",
        b'G' as u16,
        A::Shortcut(Shortcut::AdvanceSub),
    ),
    (
        "Video and audio",
        "Show subtitles 50 ms later",
        b'H' as u16,
        A::Shortcut(Shortcut::DelaySub),
    ),
    (
        "Video and audio",
        "Play audio 50 ms earlier",
        b'J' as u16,
        A::Shortcut(Shortcut::AdvanceAudio),
    ),
    (
        "Video and audio",
        "Play audio 50 ms later",
        b'K' as u16,
        A::Shortcut(Shortcut::DelayAudio),
    ),
    (
        "Video and audio",
        "Save snapshot",
        b'S' as u16 | 512,
        A::Snapshot,
    ),
    (
        "Windows",
        "Main menu",
        b'M' as u16 | 1024,
        A::Show(Panel::Menu, 0),
    ),
    ("Windows", "Library", b'B' as u16 | 256, A::Sidebar),
    (
        "Windows",
        "Queue",
        b'L' as u16 | 256,
        A::Show(Panel::Queue, 0),
    ),
    (
        "Windows",
        "Save queue",
        b'S' as u16 | 256,
        A::Browse(Purpose::SavePlaylist),
    ),
    (
        "Windows",
        "Preferences",
        b'P' as u16 | 256,
        A::Prefs(Page::General),
    ),
    (
        "Windows",
        "ShockGlass settings",
        b'G' as u16 | 256,
        A::Prefs(Page::Glass),
    ),
    (
        "Windows",
        "Media information",
        b'I' as u16 | 256,
        A::Show(Panel::Info, 0),
    ),
    (
        "Windows",
        "Mini player",
        b'M' as u16 | 256,
        A::Window(WindowOp::Mini),
    ),
    (
        "Windows",
        "Always on top",
        b'T' as u16 | 256 | 512,
        A::Toggle(P::AlwaysTop),
    ),
    (
        "Windows",
        "Keyboard shortcuts",
        VK_F1,
        A::Show(Panel::Help, 0),
    ),
    ("Windows", "About", VK_F1 | 512, A::Show(Panel::About, 0)),
    (
        "Windows",
        "Quit",
        b'Q' as u16 | 256,
        A::Window(WindowOp::Close),
    ),
];
pub fn load(dir: &Path) -> Vec<u16> {
    let mut keys: Vec<u16> = KEYS.iter().map(|x| x.2).collect();
    if let Some(text) = read_small(&dir.join("keys.txt")) {
        for line in text.lines() {
            if let Some((i, key)) = line.split_once(' ')
                && let (Ok(i), Ok(v)) = (i.parse::<usize>(), key.parse::<u16>())
                && i < keys.len()
                && v < 2048
            {
                keys[i] = v
            }
        }
    }
    keys
}
pub fn save(dir: &Path, keys: &[u16]) -> std::io::Result<()> {
    let data: String = keys
        .iter()
        .enumerate()
        .map(|(i, k)| format!("{i} {k}\n"))
        .collect();
    write_atomic(&dir.join("keys.txt"), data.as_bytes(), true)
}
pub fn label(binding: u16) -> String {
    let key = binding & 255;
    if key == 0 {
        return String::new();
    }
    let mut out = String::new();
    if binding & 256 != 0 {
        out.push_str("Ctrl + ")
    }
    if binding & 512 != 0 {
        out.push_str("Shift + ")
    }
    if binding & 1024 != 0 {
        out.push_str("Alt + ")
    }
    let key = match key {
        VK_SPACE => tr("Space"),
        VK_LEFT => "←",
        VK_RIGHT => "→",
        VK_UP => "↑",
        VK_DOWN => "↓",
        VK_ESCAPE => "Esc",
        VK_RETURN => "Enter",
        VK_OEM_COMMA => ",",
        VK_OEM_PERIOD => ".",
        VK_OEM_PLUS => "=",
        VK_OEM_MINUS => "-",
        n if (n as u8).is_ascii_alphanumeric() => {
            out.push(n as u8 as char);
            return out;
        }
        n if (VK_F1..=VK_F24).contains(&n) => return format!("{out}F{}", n - VK_F1 + 1),
        n => {
            let mut buf = [0; 80];
            let len = unsafe {
                GetKeyNameTextW(
                    (MapVirtualKeyW(n as u32, MAPVK_VK_TO_VSC) << 16) as i32,
                    buf.as_mut_ptr(),
                    80,
                )
            }
            .max(0);
            out.push_str(&String::from_utf16_lossy(&buf[..len as usize]));
            return out;
        }
    };
    out.push_str(key);
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinct_keys() {
        assert_eq!(KEYS.len(), 52);
        for (i, key) in KEYS.iter().enumerate() {
            assert!(!KEYS[..i].iter().any(|r| r.2 == key.2));
        }
        assert_eq!(label(KEYS[0].2), "Ctrl + O");
    }
}
