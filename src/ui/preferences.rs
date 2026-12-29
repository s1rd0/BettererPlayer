//! Preference pages are data. The quick panel and search reuse the same
//! controls, ranges and actions as the full settings window.
use super::*;

pub(super) fn options(p: P) -> &'static [&'static str] {
    match p {
        P::Motion => &["No animation", "Fade", "ShockGlass"],
        P::Language => &["Follow Windows", "English", "Polski"],
        P::Theme => &["Dark", "Light", "System"],
        P::TextIcon => &["Full icon", "Text only"],
        P::Profile => &["Movies", "TV shows", "Music", "Work"],
        P::Fit => &[
            "Original aspect ratio",
            "Fill and crop",
            "16:9",
            "4:3",
            "Stretch",
        ],
        P::Rotate => &["0°", "90°", "180°", "270°"],
        P::Flip => &["None", "Horizontal", "Vertical"],
        P::Repeat => &["Disabled", "Entire queue", "Current file"],
        P::Wheel => &["Disabled", "Volume", "Seek"],
        P::SideRight => &["Left", "Right"],
        P::SubLang | P::AudioLang => &["Auto", "Polish", "English", "German", "French"],
        P::SubColor => &["White", "Yellow", "Light blue", "Green", "Salmon"],
        P::SubSize => &["Very small", "Small", "Normal", "Large", "Very large"],
        P::SubOutline => &["None", "Thin", "Medium", "Thick"],
        P::SubEncoding => &["Automatic", "UTF-8", "Windows-1250", "ISO-8859-2"],
        P::SoundChannel => &[
            "Stereo",
            "Reverse stereo",
            "Left channel",
            "Right channel",
            "Dolby Surround",
        ],

        _ => &[],
    }
}
pub(super) fn option(p: P, n: i32) -> &'static str {
    tr(options(p).get(n as usize).copied().unwrap_or(""))
}
#[derive(Clone, Copy)]
enum Row {
    Heading,
    Note,
    Theme,
    IconPicker,
    Colors,
    Switch(P),
    Choice(P),
    Slider(P, &'static str, i32),
    Action(A),
    Delay(P),
    Eq,
    Preview,
}
impl Row {
    fn height(self, small: bool) -> f32 {
        match self {
            Self::Heading => 47.,
            Self::Note => 36.,
            Self::Eq => {
                if small {
                    235.
                } else {
                    283.
                }
            }
            Self::Slider(..) if small => 70.,
            Self::Preview => 163.,
            Self::IconPicker => 56.,
            Self::Choice(_) if small => 52.,
            Self::Action(_) => 48.,
            _ => 46.,
        }
    }
}
fn page(p: Page) -> &'static [(&'static str, Row)] {
    use Row::*;
    match p {
        Page::General => &[
            ("Appearance", Heading),
            ("Theme", Theme),
            ("App icon", IconPicker),
            ("Accent color", Colors),
            ("Interface language", Choice(P::Language)),
            ("Playback profile", Choice(P::Profile)),
            ("Startup", Heading),
            ("Remember window size and state", Switch(P::RememberSize)),
            ("Play files when opened", Switch(P::Autoplay)),
            ("Start in full screen", Switch(P::FullStart)),
            ("Player", Heading),
            ("Customize ShockGlass", Action(A::Prefs(Page::Glass))),
            ("Keyboard shortcuts", Action(A::Show(Panel::Help, 0))),
            ("Show welcome screen", Action(A::Show(Panel::Onboard, 0))),
            ("Reset to defaults", Action(A::Reset(Reset::All))),
        ],
        Page::Interface => &[
            ("Window", Heading),
            ("Always on top", Switch(P::AlwaysTop)),
            ("Pause when minimized", Switch(P::PauseMin)),
            ("Show file extension in title", Switch(P::ShowExt)),
            ("Library position", Choice(P::SideRight)),
            ("Interface scale", Slider(P::UiScale, "%", 5)),
            ("Playback controls", Heading),
            ("Auto-hide controls in windowed mode", Switch(P::IdleBars)),
            ("Hide after", Slider(P::HideTime, " s", 1)),
            ("On-screen messages", Switch(P::Osd)),
            ("Tooltips", Switch(P::Hints)),
            ("Higher contrast", Switch(P::Contrast)),
            ("Toggle mini player", Action(A::Window(WindowOp::Mini))),
        ],
        Page::Glass => &[
            ("Animations", Heading),
            ("Window and panel transitions", Choice(P::Motion)),
            ("Refraction strength", Slider(P::GlassPower, "%", 5)),
            ("Transition duration", Slider(P::MotionTime, "%", 5)),
            ("Highlight sliders and switches", Switch(P::Sheen)),
            ("Accent color", Colors),
            (
                "At 100%, panels open in 400 ms and views switch in 418 ms.",
                Note,
            ),
            ("Preview", Heading),
            ("Try ShockGlass", Preview),
            (
                "Restore default appearance",
                Action(A::Reset(Reset::Appearance)),
            ),
        ],
        Page::Privacy => &[
            ("Data on this computer", Heading),
            ("Remember recently opened files", Switch(P::Recent)),
            ("History size", Slider(P::HistorySize, "", 5)),
            ("Remember playback positions", Switch(P::Resume)),
            ("Restore the local file queue", Switch(P::RestoreQueue)),
            (
                "Stream addresses are excluded from history and autosave.",
                Note,
            ),
            (
                "Clear history and playback positions",
                Action(A::Reset(Reset::History)),
            ),
        ],
        Page::Controls => &[
            ("Mouse and keyboard", Heading),
            ("Click video to play or pause", Switch(P::ClickPause)),
            ("Double-click for full screen", Switch(P::DblFull)),
            ("Mouse wheel", Choice(P::Wheel)),
            ("Reverse mouse wheel", Switch(P::WheelInvert)),
            ("Seek step", Slider(P::Skip, " s", 1)),
            ("Volume step", Slider(P::VolumeStep, "%", 1)),
            ("Enable keyboard shortcuts", Switch(P::Shortcuts)),
            ("Edit keyboard shortcuts", Action(A::Show(Panel::Help, 0))),
        ],
        Page::Playback => &[
            ("Playback", Heading),
            ("Speed", Slider(P::Speed, "×", 5)),
            ("Play on open", Switch(P::Autoplay)),
            ("Stop after each file", Switch(P::StopLast)),
            ("Repeat", Choice(P::Repeat)),
            ("Shuffle playback", Switch(P::Shuffle)),
            ("Skip interval", Slider(P::Skip, " s", 1)),
            ("A-B loop", Heading),
            ("Set start A", Action(A::IntervalA)),
            ("Set end B", Action(A::IntervalB)),
            ("Clear A-B loop", Action(A::IntervalClear)),
            ("Time", Heading),
            ("Sleep timer", Action(A::ChooseSleep)),
            ("Jump to time…", Action(A::Show(Panel::Jump, 0))),
            ("Media information", Action(A::Show(Panel::Info, 0))),
        ],
        Page::Video => &[
            ("Video", Heading),
            ("Flip", Choice(P::Flip)),
            ("Rotation", Choice(P::Rotate)),
            ("Zoom", Slider(P::Zoom, "%", 5)),
            ("Aspect ratio", Choice(P::Fit)),
            ("Deinterlace", Switch(P::Deinterlace)),
            ("Video filters", Heading),
            ("Brightness", Slider(P::Bright, "%", 1)),
            ("Contrast", Slider(P::ContrastVideo, "%", 1)),
            ("Saturation", Slider(P::Saturation, "%", 1)),
            ("Gamma", Slider(P::Gamma, "%", 1)),
            ("Reset video", Action(A::Reset(Reset::Video))),
            ("Save snapshot as PNG…", Action(A::Snapshot)),
        ],
        Page::Sound => &[
            ("Audio", Heading),
            ("Audio language", Choice(P::AudioLang)),
            ("Stereo mode", Choice(P::SoundChannel)),
            ("Allow volume up to 200%", Switch(P::Boost)),
            ("Remember volume", Switch(P::RememberVolume)),
            ("Startup volume", Slider(P::StartVolume, "%", 1)),
            ("Synchronization", Heading),
            ("Audio delay", Delay(P::AudioDelay)),
            ("Offset", Slider(P::AudioDelay, " ms", 50)),
            ("Equalizer", Heading),
            ("Graphic equalizer", Switch(P::EqOn)),
            ("Graphic equalizer", Eq),
            ("Reset audio settings", Action(A::Reset(Reset::Audio))),
        ],
        Page::Subs => &[
            ("Subtitles", Heading),
            ("Show subtitles", Switch(P::SubEnabled)),
            ("Detect nearby subtitle files", Switch(P::SubAuto)),
            ("Subtitle language", Choice(P::SubLang)),
            ("Encoding", Choice(P::SubEncoding)),
            ("Add subtitle file…", Action(A::Browse(Purpose::Subtitle))),
            ("Match to queue…", Action(A::StartMatch)),
            ("Synchronization", Heading),
            ("Subtitle delay", Delay(P::SubDelay)),
            ("Offset", Slider(P::SubDelay, " ms", 50)),
            ("Text appearance", Heading),
            ("Size", Choice(P::SubSize)),
            ("Color", Choice(P::SubColor)),
            ("Outline", Choice(P::SubOutline)),
            ("Text opacity", Slider(P::SubOpacity, "%", 1)),
            ("Background opacity", Slider(P::SubBack, "%", 1)),
            ("Bold", Switch(P::SubBold)),
            ("Bottom margin", Slider(P::SubPosition, " px", 5)),
            ("Style and language apply when you open a file.", Note),
            ("Apply to current file", Action(A::Reload)),
            ("Reset subtitle style", Action(A::Reset(Reset::Subs))),
        ],
        Page::Library => &[
            ("Folders", Heading),
            ("Videos    ", Action(A::SetRoot(0))),
            ("Music    ", Action(A::SetRoot(1))),
            ("Include subfolders", Switch(P::SubFolders)),
            ("Library thumbnails", Switch(P::Thumbnails)),
            ("Timeline preview", Switch(P::TimelinePreview)),
            ("Queue", Heading),
            ("Number queue items", Switch(P::QueueNumbers)),
            ("Load playlist…", Action(A::Browse(Purpose::Playlist))),
            ("Save playlist…", Action(A::Browse(Purpose::SavePlaylist))),
            ("Clear favorites", Action(A::Reset(Reset::Favorites))),
        ],
        Page::Network => &[
            ("Network streams", Heading),
            ("Allow stream addresses", Switch(P::AllowNetwork)),
            ("Network buffer", Slider(P::NetworkCache, " ms", 100)),
            (
                "The new buffer size applies the next time you open a file.",
                Note,
            ),
            ("Open stream…", Action(A::Show(Panel::Network, 0))),
        ],
        Page::Performance => &[
            ("Decoding and buffering", Heading),
            ("Direct3D 11 video", Switch(P::GpuVideo)),
            (
                "Keep supported local videos and subtitles on the GPU. Turn this off for compatibility mode.",
                Note,
            ),
            (
                "Hardware decoding in compatibility mode without subtitles",
                Switch(P::HwDecode),
            ),
            ("Skip late frames", Switch(P::DropLate)),
            ("Local file buffer", Slider(P::FileCache, " ms", 50)),
            ("Decoder settings apply when you open a file.", Note),
            ("Reopen current media", Action(A::Reload)),
            ("Diagnostics", Heading),
            ("The interface uses the WARP software renderer.", Note),
            (
                "Show media information and statistics",
                Action(A::Show(Panel::Info, 0)),
            ),
        ],
        Page::Tools => &[
            ("Tools", Heading),
            ("Convert file…", Action(A::Show(Panel::Convert, 0))),
            (
                "Preview capture device…",
                Action(A::Show(Panel::Capture, 0)),
            ),
            ("Save snapshot as PNG…", Action(A::Snapshot)),
            ("Media information", Action(A::Show(Panel::Info, 0))),
            ("Mini player", Action(A::Window(WindowOp::Mini))),
        ],
        Page::About => &[
            ("Betterer Player", Heading),
            ("Engine  ·  libVLC ", Note),
            ("Design  ·  VLC Redesign, Juxtopposed", Note),
            ("Animations  ·  ShockGlass, Direct3D 11", Note),
            ("About and licenses", Action(A::Show(Panel::About, 0))),
        ],
    }
}
impl App {
    pub(super) fn colors(&mut self, g: &G, b: Rect, round: bool) {
        let w = b.w / ACCENTS.len() as f32;
        for i in 0..ACCENTS.len() {
            let c = settings::accent_color(i, g.light);
            let r = rect(b.x + i as f32 * w, b.y, w, b.h);
            let key = A::Value(P::Accent, i as i32);
            self.hit(key, r, "");
            let on = self.prefs[P::Accent] == i as i32;
            let size = if round {
                42f32.min(w * 0.63)
            } else {
                20f32.min(w - 8.)
            };
            let outer = if round { size + 17. } else { w - 2. };
            if on || self.hot == key {
                g.stroke(
                    r.center(outer, if round { outer } else { 34. }),
                    c,
                    if round { outer * 0.5 } else { 5. },
                    if on { 0.83 } else { 0.4 },
                );
            }
            if !round {
                g.raw(
                    r.center(w - 5., 30.),
                    if on {
                        blend(g.theme(0x151515), c, 0.24)
                    } else {
                        g.theme(0x090909)
                    },
                    4.,
                    1.,
                )
            }
            g.raw(
                r.center(size, size),
                c,
                if round { size / 2. } else { 1. },
                if round && !on { 0.7 } else { 1. },
            )
        }
    }
    fn icon_picker(&mut self, g: &G, b: Rect) {
        let w = (b.w - 8.) * 0.5;
        let small = w < 112.;
        for (i, label) in options(P::TextIcon).iter().enumerate() {
            let item = rect(b.x + i as f32 * (w + 8.), b.y, w, b.h);
            let name = tr(label);
            let on = self.prefs[P::TextIcon] == i as i32;
            let k = self.react(A::Value(P::TextIcon, i as i32), item, label);
            g.fill(item, 0x191919, 7., 1.);
            if on || k > 0. {
                g.fill(item, g.accent, 7., if on { 0.13 } else { k * 0.08 });
            }
            g.stroke(
                item,
                if on { g.accent } else { 0x353535 },
                7.,
                if on { 0.95 } else { 0.72 },
            );
            let font = if small { 11. } else { 13. };
            let side = if small { 20. } else { 24. };
            let gap = if small { 5. } else { 9. };
            let text_w = g.measure(name, font).min(w - side - gap - 6.);
            let x = item.cx() - (side + gap + text_w) * 0.5;
            g.brand_variant(rect(x, item.y, side, item.h), side, i == 1);
            g.text(
                name,
                rect(x + side + gap - 1., item.y, text_w + 3., item.h),
                font,
                if on { g.accent } else { 0xd5d5d5 },
                Left,
            );
        }
    }
    pub(super) fn segmented(&mut self, g: &G, b: Rect, p: P) {
        let values = options(p);
        let w = b.w / values.len().max(1) as f32;
        g.fill(b, 0x080808, 6., 1.);
        for (i, &label) in values.iter().enumerate() {
            let cell = rect(b.x + i as f32 * w + 2., b.y + 2., w - 3., b.h - 4.);
            let k = self.react(A::Value(p, i as i32), cell, label);
            let on = self.prefs[p] == i as i32;
            g.fill(
                cell,
                if on {
                    blend(g.theme(0x0d0d0d), g.accent, 0.15)
                } else {
                    blend(0x1b1b1b, 0x292929, k)
                },
                4.,
                1.,
            );
            g.text(
                tr(label),
                cell,
                if cell.w < 80. { 11. } else { 13. },
                if on { g.accent } else { 0xbdbdbd },
                Center,
            );
        }
    }
    pub(super) fn switch(&mut self, g: &G, b: Rect, p: P, name: &str) {
        let k = self.react(A::Toggle(p), b, name);
        let on = self.prefs.on(p);
        let m = self.toggles[p as usize];
        let t = if m.running(self.now) {
            smooth(m.at(self.now))
        } else {
            self.prefs[p] as f32
        };
        let slot = b.center(65., 30.);
        g.fill(slot, 0x050505, 5., 1.);
        g.fill(
            slot.pad(2.),
            blend(g.theme(0x151515), g.accent, 0.15 * t),
            4.,
            1.,
        );
        let knob = rect(slot.x + 2. + 35. * t, slot.y + 2., 26., 26.);
        let label = rect(slot.x + if on { 1. } else { 29. }, slot.y, 35., 30.);
        g.text(
            if on { "ON" } else { "OFF" },
            label,
            11.,
            if on { g.accent } else { 0xababab },
            Center,
        );
        g.fill(knob, blend(g.theme(0x404040), g.accent, t), 3., 1.);
        if self.prefs.on(P::Sheen) {
            g.gradient(knob, 0xffffff, 0xffffff, 3., 0.07 + 0.15 * k, 0.);
        }
    }
    fn slider(&mut self, g: &G, b: Rect, p: P, step: i32) {
        let (lo, hi) = p.range();
        let t = (self.prefs[p] - lo) as f32 / (hi - lo) as f32;
        let k = self.react(A::Slider(p, step), b, "");
        let rail = b.center(b.w, 20.);
        let x = rail.x + 6. + (rail.w - 12.) * t;
        g.fill(rail, 0x0a0a0a, 6., 1.);
        g.stroke(rail, 0x212121, 6., 1.);
        g.fill(
            rect(rail.x + 2., rail.y + 2., x - rail.x + 2., 16.),
            g.accent,
            4.,
            0.2,
        );
        let knob = rect(x - 4., rail.y + 2., 8., 16.);
        g.fill(knob, g.accent, 3., 1.);
        if self.prefs.on(P::Sheen) {
            g.gradient(knob, 0xffffff, 0xffffff, 3., 0.08 + 0.2 * k, 0.)
        }
    }
    fn equalizer(&mut self, g: &G, b: Rect, small: bool) {
        let selected = self
            .eq_preset
            .and_then(|i| self.engine.presets.get(i))
            .map(|p| p.name.clone())
            .unwrap_or_else(|| tr("Custom settings").to_string());
        self.drop_down(g, A::Preset, rect(b.x, b.y + 3., b.w, 34.), &selected);
        let w = b.w / 11.;
        let size = if small { 10. } else { 12. };
        for i in 0..=10 {
            let db = if i == 0 {
                self.prefs[P::EqGain]
            } else {
                self.prefs.eq[i - 1]
            };
            let x = b.x + (i as f32 + 0.5) * w;
            let touch = rect(x - w * 0.46, b.y + 51., w * 0.92, b.h - 112.);
            let rail = touch.center(14f32.min(w * 0.42), touch.h);
            let dbf = db as f32 * 0.1;
            self.hit(A::EqBand(i), touch, &format!("{dbf:.1} dB"));
            g.fill(rail, 0x080808, 5., 1.);
            g.stroke(rail, 0x222222, 5., 1.);
            let y = rail.cy() - db as f32 * 0.005 * (rail.h * 0.5 - 5.);
            g.fill(
                rect(
                    rail.x + 3.,
                    y.min(rail.cy()),
                    rail.w - 6.,
                    (rail.cy() - y).abs(),
                ),
                g.accent,
                2.,
                0.29,
            );
            g.fill(
                rect(x - 12f32.min(w * 0.37), y - 4., 24f32.min(w * 0.74), 8.),
                if self.prefs.on(P::EqOn) {
                    g.accent
                } else {
                    0x656565
                },
                4.,
                1.,
            );
            let freq = if i == 0 {
                0.
            } else {
                self.engine.frequencies[i - 1]
            };
            let label = if i == 0 {
                "Pre".into()
            } else if freq >= 1000. {
                format!("{}k", freq / 1000.)
            } else {
                format!("{}", freq as i32)
            };
            g.text(
                &label,
                rect(x - w / 2., rail.bottom() + 6., w, 20.),
                size,
                0xa0a0a0,
                Center,
            );
            g.text(
                &if small {
                    format!("{dbf:.0}")
                } else {
                    format!("{dbf:.1}")
                },
                rect(x - w / 2., rail.bottom() + 27., w, 20.),
                size,
                0xcacaca,
                Center,
            );
        }
    }
    fn pref_caption(&self, g: &G, name: &'static str, kind: Row) -> String {
        match kind {
            Row::Action(A::IntervalA) if self.loop_a.is_some() => format!(
                "{}{}",
                tr("Start A   "),
                timestamp(self.loop_a.unwrap(), false)
            ),
            Row::Action(A::IntervalB) if self.loop_b.is_some() => format!(
                "{}{}",
                tr("End B   "),
                timestamp(self.loop_b.unwrap(), false)
            ),
            Row::Action(A::ChooseSleep) if self.sleep_until > 0. => format!(
                "{}{} min",
                tr("Stop in "),
                ((self.sleep_until - self.now) / 60000.).ceil()
            ),
            Row::Action(A::SetRoot(i)) => format!("{}{}", tr(name), self.root(i == 1).display()),
            _ if name == APP_NAME => format!("{APP_NAME} {VERSION}"),
            _ if name.starts_with("Engine  ·") => format!("{}{}", tr(name), self.engine.version),
            _ if name.starts_with("At 100%") && !self.system_motion => {
                tr("Animations are disabled in Windows settings.").into()
            }
            _ if name.starts_with("The interface uses the WARP") && !g.software() => {
                tr("The interface and ShockGlass use Direct3D 11.").into()
            }
            _ => tr(name).to_string(),
        }
    }
    fn settings_body(&mut self, g: &G, b: Rect, rows: &[(&'static str, Row)], small: bool) {
        let pad = if small { 20. } else { 26. };
        let height = 18. + rows.iter().map(|(_, r)| r.height(small)).sum::<f32>();
        let mut y = self.begin_scroll(g, Scroll::Content, b, height) + 4.;
        for &(name, kind) in rows {
            let h = kind.height(small);
            let r = rect(b.x + pad, y, b.w - 2. * pad, h);
            y += h;
            if !r.intersect(b).valid() {
                continue;
            }
            let right = if small {
                r.w * 0.58
            } else {
                318f32.min(r.w * 0.51)
            };
            let mut ctl = rect(r.right() - right, r.cy() - 17., right, 34.);
            let left = rect(r.x, r.y, r.w - right - 13., r.h);
            let label = self.pref_caption(g, name, kind);
            match kind {
                Row::Heading => g.label(&label, r.offset(0., 4.), 16., 0xe3e3e3, Left, 500, 1.),
                Row::Note => {
                    g.text(&label, r, if small { 11. } else { 13. }, 0x8e8e8e, Left);
                    self.hit(A::Block, r, &label);
                }
                Row::Switch(p) => {
                    g.text(&label, rect(r.x, r.y, r.w - 85., r.h), 14., 0xbcbcbc, Left);
                    self.switch(g, rect(r.right() - 65., r.y, 65., r.h), p, &label);
                }
                Row::Slider(p, unit, step) => {
                    let v = self.prefs[p];
                    let text = match p {
                        P::HideTime => format!("{:.1}{unit}", v as f32 / 10.),
                        P::Speed => format!("{:.2}{unit}", v as f32 / 100.),
                        P::AudioDelay | P::SubDelay if v > 0 => format!("+{v}{unit}"),
                        _ => format!("{v}{unit}"),
                    };
                    if small {
                        g.text(&label, rect(r.x, r.y, r.w - 90., 31.), 14., 0xbbbbbb, Left);
                        g.text(
                            &text,
                            rect(r.right() - 88., r.y, 88., 31.),
                            13.,
                            0xc6c6c6,
                            Right,
                        );
                        ctl = rect(r.x, r.y + 29., r.w, 30.);
                    } else {
                        g.text(&label, left, 14., 0xbcbcbc, Left);
                        g.text(
                            &text,
                            rect(r.right() - 84., r.y, 84., r.h),
                            13.,
                            0xc6c6c6,
                            Right,
                        );
                        ctl.w -= 88.;
                    }
                    self.slider(g, ctl, p, step);
                }
                Row::Choice(p) => {
                    g.text(&label, left, 14., 0xbcbcbc, Left);
                    self.drop_down(g, A::Choose(p), ctl, option(p, self.prefs[p]))
                }
                Row::IconPicker => {
                    g.text(&label, left, 14., 0xbcbcbc, Left);
                    self.icon_picker(g, ctl.center(ctl.w, 44.))
                }
                Row::Colors => {
                    g.text(&label, left, 14., 0xbcbcbc, Left);
                    self.colors(g, ctl, false)
                }
                Row::Theme => {
                    g.text(&label, left, 14., 0xbcbcbc, Left);
                    self.segmented(g, ctl, P::Theme)
                }
                Row::Action(key) => self.button(g, key, r.center(r.w, h - 12.), &label, false),
                Row::Eq => self.equalizer(g, r, small),
                Row::Delay(p) => self.sync_line(g, r, p),
                Row::Preview => {
                    g.fill(r.center(r.w, h - 8.), 0x171717, 8., 1.);
                    let button = rect(r.x + 16., r.cy() - 18., 174f32.min(r.w * 0.46), 36.);
                    self.button(g, A::TestGlass, button, "Try effect", true);
                    let demo = rect(
                        button.right() + 12.,
                        r.y + 16.,
                        r.right() - button.right() - 26.,
                        r.h - 32.,
                    );
                    if let Some(dest) = &mut self.test_dest {
                        *dest = demo;
                        self.test_origin = button;
                    } else {
                        self.demo(g, demo);
                    }
                }
            }
        }
        self.end_scroll(g, Scroll::Content);
    }
    pub(super) fn demo(&self, g: &G, b: Rect) {
        g.shadow(b, 9., 0.5);
        g.fill(b, 0x0b0b0b, 9., 1.);
        g.stroke(b, 0x303030, 9., 1.);
        g.glyph(
            0xe7f0,
            rect(b.x + 12., b.y + 10., 32., 28.),
            17.,
            g.accent,
            1.,
        );
        g.text(
            tr("Subtitles"),
            rect(b.x + 47., b.y + 10., b.w - 57., 28.),
            14.,
            0xd1d1d1,
            Left,
        );
        g.check(rect(b.x + 12., b.y + 49., 32., 31.), g.accent, 1.);
        for (i, lang) in ["Polish", "English"].into_iter().enumerate() {
            g.text(
                tr(lang),
                rect(b.x + 47., b.y + 49. + i as f32 * 33., b.w - 57., 31.),
                14.,
                if i == 0 { 0xcacaca } else { 0x8a8a8a },
                Left,
            );
        }
    }

    pub(super) fn preferences(&mut self, g: &G, b: Rect) {
        self.modal(g, b, "");
        let nav_width = (b.w * 0.235).clamp(155., 201.);
        let pane = rect(b.x + 7., b.y + 57., nav_width, b.h - 64.);
        g.fill(pane, 0x191919, 6., 1.);
        self.edit_field(
            g,
            Field::PrefSearch,
            rect(b.x + 7., b.y + 8., nav_width, 34.),
            "Search",
            true,
        );
        let query = self.value(Field::PrefSearch).trim().to_lowercase();
        let header = if query.is_empty() {
            format!("{}{}", tr("Preferences   /   "), tr(self.page.title()))
        } else {
            tr("Search results").to_string()
        };
        g.text(
            &header,
            rect(pane.right() + 32., b.y, b.right() - pane.right() - 95., 50.),
            16.,
            0xcfcfcf,
            Left,
        );
        let icons = [
            0xe9e9, 0xe7c9, 0xe91b, 0xea18, 0xe765, 0xe768, 0xe8b2, 0xe767, 0xe7f0, 0xe8b7, 0xe968,
            0xe9d9, 0xe90f, 0xe946,
        ];
        let mut y = self.begin_scroll(
            g,
            Scroll::Left,
            rect(pane.x + 3., pane.y + 5., pane.w - 6., pane.h - 10.),
            773.,
        );
        let mut results = vec![];
        for (i, p) in Page::ALL.into_iter().enumerate() {
            if i % 5 == 0 {
                g.text(
                    tr(["Application", "Media", "System"][i / 5]),
                    rect(pane.x + 17., y, pane.w - 32., 39.),
                    13.,
                    0x898989,
                    Left,
                );
                y += 39.
            }
            let item = rect(pane.x + 5., y + 2., pane.w - 10., 41.);
            y += 46.;
            let on = query.is_empty() && self.page == p;
            let name = tr(p.title());
            if !query.is_empty() {
                let all = name.to_lowercase().contains(&query);
                let mut first = true;
                for &row in page(p) {
                    if !matches!(row.1, Row::Heading | Row::Note)
                        && (all || tr(row.0).to_lowercase().contains(&query))
                    {
                        if first {
                            results.push((p.title(), Row::Heading));
                            first = false
                        }
                        results.push(row);
                    }
                }
            }
            if !item.intersect(pane).valid() {
                continue;
            }
            let k = self.react(A::Prefs(p), item, "");
            if on || k > 0. {
                g.fill(item, 0x242424, 4., if on { 1. } else { k })
            }
            g.glyph(
                icons[i],
                rect(item.x + 5., item.y, 33., item.h),
                17.,
                if on { g.accent } else { 0x989898 },
                1.,
            );
            g.text(
                name,
                rect(item.x + 45., item.y, item.w - 47., item.h),
                14.,
                if on {
                    0xffffff
                } else {
                    blend(0xa6a6a6, 0xe1e1e1, k)
                },
                Left,
            )
        }
        self.end_scroll(g, Scroll::Left);
        let area = rect(
            pane.right() + 6.,
            b.y + 51.,
            b.right() - pane.right() - 7.,
            b.h - 54.,
        );
        let rows = if query.is_empty() {
            page(self.page)
        } else {
            &results
        };
        if rows.is_empty() {
            g.text(tr("No matching settings"), area, 15., 0x949494, Center)
        } else {
            self.settings_body(g, area, rows, area.w < 540.)
        }
    }
    pub(super) fn quick(&mut self, g: &G, b: Rect) {
        self.tabs(
            g,
            b,
            &[
                ("Playback", 0),
                ("Video", 0xe8b2),
                ("Audio", 0xe767),
                ("Subtitles", 0xe7f0),
            ],
        );
        let p = [Page::Playback, Page::Video, Page::Sound, Page::Subs][self.panel.tab];
        self.settings_body(g, rect(b.x, b.y + 51., b.w, b.h - 167.), page(p), true);
        g.fill(
            rect(b.x + 1., b.bottom() - 111., b.w - 2., 1.),
            0x232323,
            0.,
            1.,
        );
        let label = format!(
            "{}{}",
            tr("Profile   ·   "),
            option(P::Profile, self.prefs[P::Profile])
        );
        self.drop_down(
            g,
            A::Choose(P::Profile),
            rect(b.x + 20., b.bottom() - 96., b.w - 40., 37.),
            &label,
        );
        self.button(
            g,
            A::Prefs(p),
            rect(b.x + 20., b.bottom() - 48., b.w - 40., 32.),
            "Open all preferences",
            false,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn choices_cover_valid_settings() {
        for &p in P::ALL {
            let labels = options(p);
            if !labels.is_empty() {
                assert_eq!(p.range(), (0, labels.len() as i32 - 1), "{p:?}")
            }
        }
        for p in Page::ALL {
            assert!(!page(p).is_empty());
        }
    }
}
