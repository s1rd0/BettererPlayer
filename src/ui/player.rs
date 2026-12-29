use super::*;

fn idle(g: &G, b: Rect) {
    let base = b.y + b.h * 0.755;
    g.raw(b, 0x2b2a28, 9., 1.);
    g.gradient(
        rect(b.x, base, b.w, b.bottom() - base),
        0x252422,
        0x2b2a28,
        0.,
        1.,
        1.,
    );
    let side = (b.w * 0.38).min(b.h * 0.415);
    let unit = side / 17.;
    let (white, gray, black, blush) = (0xffffff, 0xe0e0e0, 0x060606, 0xffd5e0);
    let snap = |v: f32| (v * g.dpi).round() / g.dpi;
    let x = |i: i32| snap(b.cx() - side * 0.5 + i as f32 * unit);
    let y = |j: i32| snap(base - side + j as f32 * unit);
    // Hand-aligned blocks preserve the pixel art at fractional DPI.
    for (i, j, w, h, c) in [
        (1, 2, 12, 4, gray),
        (2, 6, 10, 2, gray),
        (3, 8, 8, 1, gray),
        (1, 0, 1, 1, white),
        (1, 1, 1, 1, gray),
        (2, 1, 1, 1, white),
        (3, 2, 6, 1, white),
        (12, 0, 1, 1, white),
        (12, 1, 1, 1, gray),
        (11, 1, 1, 1, white),
        (10, 2, 1, 1, white),
        (0, 4, 2, 1, black),
        (0, 6, 2, 1, black),
        (12, 4, 2, 1, black),
        (12, 6, 2, 1, black),
        (3, 4, 1, 1, black),
        (8, 4, 1, 1, black),
        (2, 5, 2, 1, blush),
        (8, 5, 2, 1, blush),
        (5, 6, 1, 1, black),
        (4, 7, 1, 1, black),
        (6, 7, 1, 1, black),
        (4, 9, 6, 8, gray),
        (9, 9, 1, 2, white),
        (10, 11, 1, 6, gray),
        (11, 12, 1, 5, gray),
        (12, 13, 2, 3, gray),
        (12, 16, 1, 1, gray),
        (4, 12, 1, 5, white),
        (3, 16, 1, 1, white),
        (7, 12, 1, 5, white),
        (6, 16, 1, 1, white),
        (9, 15, 1, 2, white),
        (10, 14, 1, 1, white),
        (14, 9, 1, 1, white),
        (15, 10, 1, 1, white),
        (16, 11, 1, 2, white),
        (14, 13, 2, 1, white),
    ] {
        g.raw(
            rect(x(i), y(j), x(i + w) - x(i), y(j + h) - y(j)),
            c,
            0.,
            1.,
        )
    }
}

impl App {
    fn audio(&self, g: &G, b: Rect) {
        g.fill(b, 0x141414, 9., 1.);
        let side = (b.w * 0.55).min(b.h * 0.54).min(245.);
        let disc = b.center(side, side).offset(0., -32.);
        g.shadow(disc, 12., 1.);
        g.gradient(
            disc,
            blend(0x171717, g.accent, 0.37),
            blend(0x070707, g.accent, 0.12),
            12.,
            1.,
            1.,
        );
        for i in 1..=5 {
            g.ring(
                disc.cx(),
                disc.cy(),
                side * (0.36 + i as f32 * 0.014),
                0xffffff,
                0.8,
                0.08,
            )
        }
        g.dot(disc.cx(), disc.cy(), side * 0.26, 0x171717, 0.9);
        g.glyph(0xe8d6, disc, side * 0.195, g.accent, 1.);
        let info = &self.state.details;
        let title = if info.title.is_empty() {
            self.title()
        } else {
            info.title.clone()
        };
        g.label(
            &title,
            rect(b.x + 16., disc.bottom() + 14., b.w - 32., 29.),
            19.,
            0xe3e3e3,
            Center,
            600,
            1.,
        );
        let mut details = [&info.artist, &info.album]
            .into_iter()
            .filter(|s| !s.is_empty())
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("   ·   ");
        if details.is_empty() && info.rate > 0 {
            details = format!(
                "{}   ·   {:.1} kHz",
                info.audio_codec,
                info.rate as f32 / 1000.
            )
        }
        g.text(
            &details,
            rect(b.x + 16., disc.bottom() + 44., b.w - 32., 24.),
            14.,
            0xa0a0a0,
            Center,
        );
    }
    pub(super) fn movie(&mut self, g: &G, b: Rect, small: bool) {
        if !b.valid() {
            return;
        }
        if self.state.status == Status::Error && !small {
            g.fill(b, 0x161616, 9., 1.);
            g.glyph(
                0xe7ba,
                b.center(50., 50.).offset(0., -55.),
                34.,
                g.accent,
                1.,
            );
            g.text(
                &self.state.error,
                b.center(b.w - 30., 32.).offset(0., -3.),
                16.,
                0xd5d5d5,
                Center,
            );
            self.button(
                g,
                A::Browse(Purpose::Media),
                b.center(165., 36.).offset(0., 54.),
                "Open another file",
                true,
            );
            return;
        }
        if !self.active() || self.queue.current().is_none() {
            idle(g, b);
            return;
        }
        let info = &self.state.details;
        let Some(frame) = &g.frame else {
            if self.state.status != Status::Opening
                && (info.width == 0 && info.channels > 0
                    || self
                        .queue
                        .current()
                        .is_some_and(|p| p.kind == FileType::Sound))
            {
                if small {
                    g.fill(b, 0x141414, 4., 1.);
                    g.glyph(0xe8d6, b, b.h * 0.3, g.accent, 1.)
                } else {
                    self.audio(g, b)
                }
            } else {
                g.raw(b, 0x090909, 0., 1.);
                if !small {
                    g.text(tr("Opening…"), b, 15., 0x9b9b9b, Center)
                }
            }
            return;
        };
        let ratio = if info.width > 0 && info.height > 0 {
            info.width as f32 * info.sar / info.height as f32
        } else {
            frame.width as f32 / frame.height as f32
        };
        let ratio = match self.prefs[P::Fit] {
            2 => 16. / 9.,
            3 => 4. / 3.,
            _ => ratio.clamp(0.01, 100.),
        };
        let angle = self.prefs[P::Rotate];
        let target = if angle % 2 != 0 {
            b.center(b.h, b.w)
        } else {
            b
        };
        let h = if self.prefs[P::Fit] == 1 {
            target.h.max(target.w / ratio)
        } else {
            target.h.min(target.w / ratio)
        };
        let output = if self.prefs[P::Fit] == 4 {
            target
        } else {
            target.center(h * ratio, h)
        };
        let zoom = self.prefs[P::Zoom] as f32 * 0.01;
        g.raw(b, 0, 0., 1.);
        g.draw_video(
            b,
            output.center(output.w * zoom, output.h * zoom),
            angle,
            self.prefs[P::Flip],
        );
    }
    fn top_bar(&mut self, g: &G, b: Rect) {
        let y = b.y + 6.;
        g.fill(b, 0x1b1b1b, 0., 1.);
        g.icon("title-logo", rect(13., y, 24., 28.), 1., 1., 0);
        self.hit(A::Show(Panel::About, 0), rect(8., y, 33., 28.), "About");
        self.icon(
            g,
            A::Show(Panel::Menu, 0),
            rect(51., y, 28., 28.),
            "menu",
            "Menu   ·   Alt + M",
            self.panel.panel == Panel::Menu,
        );
        self.icon(
            g,
            A::Sidebar,
            rect(89., y, 28., 28.),
            "sidebar",
            "Library   ·   Ctrl + B",
            self.side.open,
        );
        g.fill(rect(126., b.y + 11., 1., 18.), 0x3c3c3c, 0., 1.);
        let fw = (b.w * 0.32 - 135.).clamp(86., 155.);
        let folder = rect(137., y, fw, 28.);
        let k = self.react(
            A::Browse(Purpose::Media),
            folder,
            "Open file   ·   Ctrl + O",
        );
        g.icon(
            "folder",
            rect(137., y, 28., 28.),
            1.,
            1.,
            if k > 0. {
                blend(0x939393, 0xffffff, k)
            } else {
                0
            },
        );
        let parent = self
            .queue
            .current()
            .filter(|i| !is_url(&i.path))
            .and_then(|i| Path::new(&i.path).parent())
            .map(Path::to_owned)
            .unwrap_or_else(|| self.root(false));
        let name = if parent == self.location.videos {
            tr("Videos").into()
        } else if parent == self.location.music {
            tr("Music").into()
        } else {
            parent
                .file_name()
                .map_or_else(|| tr("Videos").into(), |s| s.to_string_lossy().to_string())
        };
        g.text(
            &name,
            rect(169., y, fw - 36., 28.),
            14.,
            blend(0x909090, 0xe5e5e5, k),
            Left,
        );
        let width = b.w - 2. * (folder.right() + 17.).max(210.);
        if width > 60. {
            g.text(&self.title(), b.center(width, 32.), 14., 0x989898, Center)
        }
        for (i, (op, icon, hint, active)) in [
            (WindowOp::Minimize, "minimize", "Minimize", false),
            (
                WindowOp::Maximize,
                "maximize",
                if self.maximized || self.full {
                    "Restore"
                } else {
                    "Maximize"
                },
                false,
            ),
            (
                WindowOp::Fullscreen,
                "fullscreen",
                "Full screen   ·   F",
                self.full,
            ),
            (WindowOp::Close, "close", "Close   ·   Alt + F4", false),
        ]
        .into_iter()
        .enumerate()
        {
            self.icon(
                g,
                A::Window(op),
                rect(b.right() - 150. + i as f32 * 36., y - 1., 36., 30.),
                icon,
                hint,
                active,
            )
        }
    }
    pub(super) fn play_button(&mut self, g: &G, b: Rect) {
        let playing = self.playing();
        let k = self.react(
            A::Play,
            b,
            if playing {
                "Pause   ·   Space"
            } else {
                "Play   ·   Space"
            },
        );
        let b = if self.pressed.key == A::Play {
            b.pad(1.)
        } else {
            b
        };
        if k == 0. && g.accent == 0xd37918 && !g.light {
            g.icon(if playing { "pause" } else { "play" }, b, 1., 1., 0);
        } else {
            g.fill(
                b,
                blend(
                    if playing { 0x6a6a6a } else { g.accent },
                    0xffffff,
                    k * 0.14,
                ),
                6.,
                1.,
            );
            let (x, y) = (b.cx(), b.cy());
            if playing {
                for offset in [-5., 2.] {
                    g.raw(rect(x + offset, y - 6., 3., 12.), 0x151515, 1., 1.)
                }
            } else {
                g.polygon(&[(x - 4., y - 7.), (x + 6., y), (x - 4., y + 7.)], 0x121212)
            }
        }
        if self.prefs.on(P::Sheen) && k > 0. && self.glass() {
            g.gradient(b, 0xfff9ea, 0xfff9ea, 6., 0.16 * k, 0.)
        }
    }
    fn timeline(&mut self, g: &G, b: Rect) {
        if self.state.seekable {
            self.hit(A::Seek, b, "");
        }
        self.seek_bar = b;
        let rail = b.center(b.w, 28.);
        g.fill(rail, 0x090909, 6., 1.);
        let width = rail.w - 12.;
        let length = self.state.length;
        let x = |ms: i64| rail.x + 6. + width * (ms as f32 / length.max(1) as f32).clamp(0., 1.);
        let cursor = x(self.display_time);
        g.fill(
            rect(rail.x + 2., rail.y + 2., cursor - rail.x + 2., 24.),
            blend(0x0b0b0b, g.accent, 0.24),
            4.,
            1.,
        );
        if let (Some(a), Some(b)) = (self.loop_a, self.loop_b) {
            g.fill(
                rect(x(a), rail.y + 3., x(b) - x(a), 22.),
                g.accent,
                2.,
                0.34,
            )
        }
        for ms in [self.loop_a, self.loop_b].into_iter().flatten() {
            g.fill(rect(x(ms) - 1., rail.y + 3., 2., 22.), g.accent, 0., 1.)
        }
        if let Some(item) = self.queue.current() {
            for (time, _) in &item.marks {
                g.dot(x(*time), rail.y + 6., 2.1, 0xefefef, 0.78)
            }
        }
        if self.hot == A::Seek && length > 0 {
            g.fill(
                rect(self.mouse.0 - 1., rail.y + 2., 2., 24.),
                0xf5f5f5,
                1.,
                0.4,
            )
        }
        let knob = rect(cursor - 4., rail.y + 2., 8., 24.);
        g.fill(knob, g.accent, 4., if length > 0 { 1. } else { 0.6 });
        if self.prefs.on(P::Sheen) && self.glass() && self.hot == A::Seek {
            g.gradient(knob, 0xfff9ea, 0xfff9ea, 4., 0.34, 0.)
        }
    }
    fn volume_bar(&mut self, g: &G, b: Rect) {
        self.hit(A::Volume, b, "");
        let v = if self.prefs.on(P::Mute) {
            0
        } else {
            self.prefs[P::Volume]
        };
        let fraction = v as f32 / if self.prefs.on(P::Boost) { 200. } else { 100. };
        g.icon("volume0", b, 1., 1., 0);
        let x = b.x + 2.;
        let w = 85. * fraction;
        let h = 4. + fraction * 8.;
        let y = b.cy();
        let c = if fraction < 0.4 {
            blend(0x8fb20c, 0xbed00a, fraction / 0.4)
        } else if fraction < 0.75 {
            blend(0xbed00a, 0xe3a822, (fraction - 0.4) / 0.35)
        } else {
            blend(0xe3a822, 0xe04d2c, (fraction - 0.75) * 4.)
        };
        if v > 0 {
            g.polygon(
                &[(x, y - 4.), (x + w, y - h), (x + w, y + h), (x, y + 4.)],
                c,
            )
        }
        if self.hot == A::Volume || self.pressed.key == A::Volume {
            let tip = b.center(91., 34.).offset(0., -46.);
            g.shadow(tip, 6., 1.);
            g.fill(tip, 0x111111, 6., 1.);
            g.text(&format!("{v} %"), tip, 14., 0xe3e3e3, Center);
        }
    }

    fn bottom_bar(&mut self, g: &G, b: Rect) {
        g.fill(b, 0x1b1b1b, 0., 1.);
        let y = b.cy() - 14.;
        let narrow = b.w < 820.;
        let mut x = if narrow { 8. } else { 20. };
        self.icon(
            g,
            A::Prev,
            rect(x, y, 30., 28.),
            "prev",
            "Previous   ·   P",
            false,
        );
        x += 38.;
        self.play_button(g, rect(x, y, 54., 28.));
        x += 62.;
        self.icon(
            g,
            A::Next,
            rect(x, y, 30., 28.),
            "next",
            "Next   ·   N",
            false,
        );
        x += if narrow { 36. } else { 50. };
        let queue = rect(b.w - if narrow { 38. } else { 50. }, b.cy() - 16., 30., 32.);
        let gap = if narrow { 35. } else { 42. };
        let gear = queue.offset(-gap - 8., 0.);
        let tracks = gear.offset(-gap, 0.);
        let audio = tracks.offset(-gap, 0.);
        for (box_, panel, tab, name, hint) in [
            (queue, Panel::Queue, 0, "playlist", "Queue   ·   Ctrl + L"),
            (gear, Panel::Quick, 0, "settings", "Quick settings"),
            (tracks, Panel::Tracks, 2, "subtitles", "Subtitles   ·   V"),
            (audio, Panel::Tracks, 1, "audio", "Audio tracks   ·   B"),
        ] {
            self.icon(
                g,
                A::Show(panel, tab),
                box_,
                name,
                hint,
                self.panel.panel == panel && (panel != Panel::Tracks || self.panel.tab == tab),
            );
        }
        let mut right = audio.x - if narrow { 10. } else { 20. };
        if b.w >= 725. {
            self.volume_bar(g, rect(right - 89., y, 89., 28.));
            right -= 97.
        }
        let muted = self.prefs.on(P::Mute);
        self.icon(
            g,
            A::Mute,
            rect(right - 24., y - 1., 24., 30.),
            if muted || !self.prefs.on(P::Volume) {
                "mute"
            } else {
                "unmute"
            },
            "Mute   ·   M",
            muted,
        );
        right -= if narrow { 30. } else { 44. };
        let hour = self.state.length >= 3600000 || !narrow;
        let width = if narrow && !hour { 42. } else { 68. };
        let size = if narrow { 12. } else { 14. };
        let start = rect(x, y, width, 28.);
        self.hit(
            A::Show(Panel::Jump, 0),
            start,
            "Jump to time   ·   Ctrl + T",
        );
        g.text(
            &timestamp(self.display_time, hour),
            start,
            size,
            0x9b9b9b,
            Center,
        );
        x += width + 8.;
        if right - x > 150. {
            let end = rect(right - width - 5., y, width + 6., 28.);
            right = end.x - 8.;
            let label = if self.prefs.on(P::Remaining) && self.state.length > 0 {
                format!(
                    "−{}",
                    timestamp(self.state.length - self.display_time, hour)
                )
            } else {
                timestamp(self.state.length, hour)
            };
            self.hit(
                A::Toggle(P::Remaining),
                end,
                "Toggle duration and time remaining",
            );
            g.text(&label, end, size, 0x9b9b9b, Center);
        }
        self.timeline(g, rect(x, y - 3., (right - x).max(14.), 34.));
    }
    fn preview_tip(&mut self, g: &G) {
        if !(self.hot == A::Seek || self.pressed.key == A::Seek)
            || self.state.length <= 0
            || self.panel.panel != Panel::None
        {
            self.hover_ms = -1;
            return;
        }
        let b = self.seek_bar;
        let time = (((self.mouse.0 - b.x - 6.) / (b.w - 12.).max(1.)).clamp(0., 1.)
            * self.state.length as f32) as i64;
        let target = time / 200 * 200;
        if self.hover_ms != target {
            self.hover_ms = target;
            self.hover_since = self.now
        }
        let image = self
            .preview
            .as_ref()
            .filter(|_| self.prefs.on(P::TimelinePreview));
        let (w, h) = if image.is_some() {
            (266., 183.)
        } else {
            (109., 39.)
        };
        let tip = rect(
            (self.mouse.0 - w * 0.5).clamp(10., self.screen.w - w - 10.),
            b.y - h - 16.,
            w,
            h,
        );
        g.shadow(tip, 9., 1.);
        g.fill(tip, 0x151515, 9., 1.);
        g.stroke(tip, 0x303030, 9., 1.);
        if let Some(img) = image {
            g.image(img, rect(tip.x + 8., tip.y + 8., w - 16., 141.), 1.);
        }
        g.text(
            &timestamp(time, true),
            rect(tip.x, tip.bottom() - 36., w, 33.),
            14.,
            0xe9e9e9,
            Center,
        );
    }
    pub(super) fn mini_controls(&mut self, g: &G, b: Rect, floating: bool) {
        g.raw(b, 0, 6., 0.31);
        self.glyph(
            g,
            if floating {
                A::Window(WindowOp::Mini)
            } else {
                A::SideExpand
            },
            rect(b.x + 6., b.y + 6., 30., 30.),
            0xe740,
            "Restore",
            false,
        );
        self.glyph(
            g,
            if floating {
                A::Window(WindowOp::Close)
            } else {
                A::MiniClose
            },
            rect(b.right() - 36., b.y + 6., 30., 30.),
            0xe711,
            "Close",
            false,
        );
        self.icon(
            g,
            A::Prev,
            b.center(35., 35.).offset(-60., 0.),
            "prev",
            "Previous",
            false,
        );
        self.play_button(g, b.center(54., 28.));
        self.icon(
            g,
            A::Next,
            b.center(35., 35.).offset(60., 0.),
            "next",
            "Next item",
            false,
        );
        let rail = rect(b.x, b.bottom() - 11., b.w, 11.);
        if self.state.seekable {
            self.hit(A::MiniSeek, rail, "");
        }
        if self.state.length > 0 {
            g.fill(
                rect(
                    b.x,
                    b.bottom() - 3.,
                    b.w * self.display_time as f32 / self.state.length as f32,
                    3.,
                ),
                g.accent,
                0.,
                1.,
            )
        }
    }
    fn main_view(&mut self, g: &G, side: bool) {
        let s = self.screen;
        g.clear(0x1b1b1b);
        if self.mini {
            self.video = s;
            self.hit(A::Video, s, "");
            self.movie(g, s, true);
            if !self.bar_hidden {
                self.mini_controls(g, s, true)
            }
            return;
        }
        let value = smooth(self.bars.at(self.now));
        let top = 40. * value;
        let bottom = 54. * value;
        self.bottom = rect(0., s.h - bottom, s.w, 54.);
        let gutter = if self.active() { 0. } else { 10. * value };
        self.video = if self.full && self.active() {
            s
        } else {
            rect(gutter, top, s.w - 2. * gutter, s.h - top - bottom)
        };
        if !self.side.expanded || !side {
            self.hit(A::Video, self.video, "");
            self.movie(g, self.video, false);
        }
        if side {
            self.library(g);
        }
        if value > 0. {
            self.top_bar(g, rect(0., top - 40., s.w, 40.));
            if !side || !self.side.expanded {
                self.bottom_bar(g, self.bottom)
            }
        }
        if !side || !self.side.expanded {
            self.preview_tip(g)
        }
    }
    fn front(&self, g: &G) {
        if self.keyboard && self.focus != A::None {
            let b = self.find(self.focus);
            if b.valid() {
                g.stroke(b.pad(-2.), g.accent, 5., 0.95)
            }
        }
        if self.prefs.on(P::Hints)
            && self.hot != A::None
            && self.now - self.hot_since >= 600.
            && self.pressed.key == A::None
            && let Some(hit) = self.hits.iter().rev().find(|r| {
                r.key == self.hot && !r.hint.is_empty() && r.b.inside(self.mouse.0, self.mouse.1)
            })
        {
            let w = (g.measure(&hit.hint, 12.) + 24.).min(self.screen.w - 20.);
            let x = (self.mouse.0 - w * 0.5).clamp(8., self.screen.w - w - 8.);
            let b = rect(
                x,
                if hit.b.y > 49. {
                    hit.b.y - 40.
                } else {
                    hit.b.bottom() + 9.
                },
                w,
                31.,
            );
            g.shadow(b, 6., 0.8);
            g.fill(b, 0x181818, 6., 1.);
            g.stroke(b, 0x353535, 6., 1.);
            g.text(&hit.hint, b.pad(3.), 12., 0xe0e0e0, Center);
        }
        if self.message_end > self.now && !self.message.is_empty() {
            let w = (g.measure(&self.message, 14.) + 40.).min(self.screen.w - 26.);
            let b = rect(self.screen.cx() - w * 0.5, self.screen.h - 115., w, 39.);
            g.shadow(b, 9., 0.8);
            g.fill(b, 0x141414, 9., 0.97);
            g.stroke(b, 0x333333, 9., 1.);
            g.text(&self.message, b.pad(6.), 14., 0xe0e0e0, Center);
        }
    }
    fn paint_panel(&mut self, g: &G) {
        let b = self.panel.bounds;
        self.hit(A::Block, b, "");
        match self.panel.panel {
            Panel::Menu => self.menu(g, b),
            Panel::Tracks => self.tracks(g, b),
            Panel::Queue => self.queue_panel(g, b),
            Panel::Quick => self.quick(g, b),
            Panel::Prefs => self.preferences(g, b),
            Panel::Browse => self.browser_view(g, b),
            Panel::None => {}
            _ => self.dialog(g, b),
        }
    }
    pub fn render(&mut self, g: &mut G) -> Result<()> {
        self.dirty = false;
        self.screen = g.area();
        g.accent = self.accent();
        g.light = self.light();
        g.contrast = self.prefs.on(P::Contrast);
        self.hits.clear();
        self.clips.clear();
        for scroll in &mut self.scrolls {
            scroll.area = Rect::default()
        }
        let popup = self.panel.panel != Panel::None;
        if popup {
            self.panel.bounds = self.panel_bounds();
        }
        let panel_move = popup && self.panel.motion.running(self.now);
        let side_move = !popup && self.side.motion.running(self.now);
        let choice_move = !self.choice.options.is_empty()
            && self.choice.motion.running(self.now)
            && !panel_move
            && !side_move;
        let tab_move = popup && !panel_move && !choice_move && self.tab_motion.running(self.now);
        let test_move =
            popup && !panel_move && !tab_move && !choice_move && self.test_motion.running(self.now);
        let view_move = self.side.open
            && !popup
            && !side_move
            && !choice_move
            && self.view_motion.running(self.now);
        let layered = panel_move || side_move || choice_move || tab_move || test_move || view_move;
        g.begin(layered)?;
        if view_move && let Some(mut view) = self.previous_view.take() {
            view.swap(self);
            self.main_view(g, true);
            view.swap(self);
            self.previous_view = Some(view);
        } else {
            self.main_view(g, self.side.open && !side_move);
        }
        if self.panel.panel.modal() {
            self.hits.clear();
            g.raw(
                self.screen,
                0,
                0.,
                if self.panel.panel == Panel::Onboard {
                    0.75
                } else {
                    0.4
                } * smooth(self.panel.motion.at(self.now)),
            );
        }
        let mut transition = None;
        if panel_move {
            g.overlay()?;
            transition = Some((
                self.panel.anchor,
                self.panel.bounds,
                self.panel.motion,
                10.,
                false,
            ));
        } else if side_move {
            g.overlay()?;
            self.hits.clear();
            self.main_view(g, true);
            transition = Some((
                rect(89., 6., 28., 28.),
                self.library_bounds(),
                self.side.motion,
                4.,
                true,
            ));
        } else if tab_move {
            let old = self.panel.tab;
            self.panel.tab = self.previous_tab;
            if self.panel.panel == Panel::Prefs {
                self.page = Page::ALL[self.previous_tab.min(Page::About as usize)];
            }
            let count = self.hits.len();
            let pos = self.scroll(Scroll::Content).pos;
            self.paint_panel(g);
            self.hits.truncate(count);
            self.panel.tab = old;
            if self.panel.panel == Panel::Prefs {
                self.page = Page::ALL[old.min(Page::About as usize)];
            }
            self.scroll(Scroll::Content).pos = pos;
            g.overlay()?;
            transition = Some((
                self.tab_origin,
                self.panel.bounds,
                self.tab_motion,
                10.,
                false,
            ));
        } else if view_move {
            g.overlay()?;
            self.hits.clear();
            self.main_view(g, true);
            transition = Some((self.view_origin, self.view_dest, self.view_motion, 6., true));
        }
        // Defer the inline preview to the overlay only during its own transition.
        self.test_dest = test_move.then_some(Rect::default());
        if popup {
            self.paint_panel(g)
        }
        if let Some(demo) = self.test_dest.take() {
            g.overlay()?;
            if demo.valid() {
                let viewport = self.scroll(Scroll::Content).area;
                self.push_clip(g, viewport);
                self.demo(g, demo);
                self.pop_clip(g);
                transition = Some((self.test_origin, demo, self.test_motion, 9., false));
            } else {
                self.test_motion.direct(1.);
            }
        }
        if !self.choice.options.is_empty() {
            if choice_move {
                g.overlay()?
            }
            self.draw_choice(g);
            if choice_move {
                transition = Some((
                    self.choice.anchor,
                    self.choice.bounds,
                    self.choice.motion,
                    8.,
                    false,
                ))
            }
        }
        self.front(g);
        if let Some((from, to, motion, radius, home)) = transition {
            let t = motion.at(self.now);
            let lens = self.glass().then_some(Lens {
                from,
                to,
                radius,
                t,
                power: self.prefs[P::GlassPower] as f32 * 0.01,
                home,
            });
            g.compose(lens, smooth(t))?;
        } else if layered {
            g.compose(None, 1.)?
        } else {
            g.end()?
        }
        debug_assert!(self.clips.is_empty());
        g.present()?;
        Ok(())
    }
}
