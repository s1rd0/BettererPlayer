use super::*;

impl App {
    pub(super) fn find(&self, key: A) -> Rect {
        self.hits
            .iter()
            .rev()
            .find(|h| h.key == key)
            .map(|h| h.b)
            .unwrap_or_default()
    }
    pub(super) fn hit_at(&self, x: f32, y: f32) -> Hit {
        self.hits
            .iter()
            .rev()
            .find(|h| h.b.inside(x, y))
            .cloned()
            .unwrap_or_default()
    }
    pub(super) fn push_clip(&mut self, g: &G, b: Rect) {
        let clipped = self
            .clips
            .last()
            .copied()
            .unwrap_or(self.screen)
            .intersect(b);
        self.clips.push(clipped);
        g.clip(clipped);
    }
    pub(super) fn pop_clip(&mut self, g: &G) {
        self.clips.pop();
        g.unclip()
    }
    pub(super) fn hit(&mut self, key: A, b: Rect, hint: &str) {
        let b = self
            .clips
            .last()
            .copied()
            .unwrap_or(self.screen)
            .intersect(b);
        if key == A::None || !b.valid() {
            return;
        }
        self.hits.push(Hit {
            b,
            key,
            hint: tr(hint).into(),
            keyboard: !matches!(key, A::Block | A::Scroll(_) | A::Video | A::Drag(_)),
        });
    }
    pub(super) fn hover(&self, key: A) -> f32 {
        if key == A::None {
            return 0.;
        }
        if self.pressed.key == key {
            return 1.;
        }
        if self.hot == key {
            if !self.motion() {
                return 1.;
            }
            return smooth(((self.now - self.hot_since) / 105.) as f32);
        }
        if self.keyboard && self.focus == key {
            0.7
        } else {
            0.
        }
    }
    pub(super) fn react(&mut self, key: A, b: Rect, hint: &str) -> f32 {
        self.hit(key, b, hint);
        self.hover(key)
    }
    pub(super) fn icon(&mut self, g: &G, key: A, b: Rect, icon: &str, hint: &str, selected: bool) {
        let k = self.react(key, b, hint);
        if k > 0. {
            g.fill(
                b,
                if key == A::Window(WindowOp::Close) {
                    0xb43125
                } else {
                    0x464646
                },
                5.,
                k * 0.68,
            )
        }
        let tint = if selected {
            self.accent()
        } else if k > 0. {
            blend(0x929292, 0xffffff, k)
        } else {
            0
        };
        g.icon(icon, b, 1., 1., tint);
    }
    pub(super) fn glyph(&mut self, g: &G, key: A, b: Rect, code: u32, hint: &str, selected: bool) {
        let k = self.react(key, b, hint);
        if k > 0. {
            g.fill(b, 0x414141, 5., k * 0.68)
        }
        g.glyph(
            code,
            b,
            16.,
            if selected {
                self.accent()
            } else {
                blend(0x989898, 0xffffff, k)
            },
            if key == A::None { 0.35 } else { 1. },
        );
    }
    pub(super) fn button(&mut self, g: &G, key: A, b: Rect, text: &str, primary: bool) {
        let k = self.react(key, b, "");
        let bg = if primary {
            blend(g.theme(0x151515), self.accent(), 0.16 + k * 0.09)
        } else {
            blend(0x1e1e1e, 0x373737, k)
        };
        g.fill(b, bg, 5., 1.);
        g.stroke(b, 0x464646, 5., k * 0.7);
        g.label(
            tr(text),
            b.pad(3.),
            14.,
            if primary {
                blend(self.accent(), g.theme(0xffffff), 0.24)
            } else {
                0xe2e2e2
            },
            Center,
            400,
            if key == A::None { 0.5 } else { 1. },
        );
    }
    pub(super) fn drop_down(&mut self, g: &G, key: A, b: Rect, value: &str) {
        let k = self.react(key, b, "");
        g.fill(b, blend(0x1b1b1b, 0x303030, k), 5., 1.);
        g.stroke(b, 0x282828, 5., 0.6);
        g.text(
            value,
            rect(b.x + 13., b.y, b.w - 43., b.h),
            14.,
            0xc3c3c3,
            Left,
        );
        g.glyph(
            0xe70d,
            rect(b.right() - 31., b.y, 25., b.h),
            10.,
            0xbbbbbb,
            1.,
        );
    }
    pub(super) fn edit_field(&mut self, g: &G, f: Field, b: Rect, placeholder: &str, search: bool) {
        let active = self.field == f;
        let k = self.react(A::Edit(f), b, "");
        g.fill(b, 0x0a0a0a, 6., 1.);
        g.stroke(
            b,
            if active {
                self.accent()
            } else {
                blend(0x1a1a1a, 0x454545, k)
            },
            6.,
            1.,
        );
        let mut content = rect(b.x + 12., b.y + 2., b.w - 24., b.h - 4.);
        if search {
            g.glyph(0xe721, rect(b.x + 5., b.y, 27., b.h), 14., 0x999999, 1.);
            content.x += 24.;
            content.w -= 24.;
            if !self.value(f).is_empty() {
                self.glyph(
                    g,
                    A::Clear(f),
                    rect(b.right() - 29., b.cy() - 12., 24., 24.),
                    0xe711,
                    "Clear",
                    false,
                );
                content.w -= 22.;
            }
        }
        if !content.valid() {
            return;
        }
        if active {
            self.edit_box = content
        }
        let blink = self.blink;
        let input = self.edit(f);
        if f == Field::Url {
            g.clip(content);
            let line_count = input.text[..input.cursor]
                .bytes()
                .filter(|&b| b == b'\n')
                .count();
            let skip = (line_count + 1).saturating_sub((content.h / 24.).floor().max(1.) as usize);
            let mut start = 0;
            if input.text.is_empty() {
                g.text(
                    placeholder,
                    rect(content.x, content.y + 4., content.w, 24.),
                    14.,
                    0x777777,
                    Left,
                );
            }
            for (i, line) in input.text.split('\n').enumerate() {
                let end = start + line.len();
                if i >= skip {
                    let y = content.y + 4. + (i - skip) as f32 * 24.;
                    if y >= content.bottom() {
                        break;
                    }
                    let caret = input.cursor.clamp(start, end) - start;
                    let anchor = input.anchor.clamp(start, end) - start;
                    let cx = g.measure(&line[..caret], 14.);
                    let x = content.x
                        - if i == line_count {
                            (cx - content.w + 4.).max(0.)
                        } else {
                            0.
                        };
                    if active && caret != anchor {
                        let ax = g.measure(&line[..anchor], 14.);
                        g.fill(
                            rect(x + cx.min(ax), y + 2., (cx - ax).abs(), 20.),
                            g.accent,
                            1.,
                            0.4,
                        );
                    }
                    g.text(line, rect(x, y, 65535., 24.), 14., 0xd9d9d9, Left);
                    if active && i == line_count && (blink as i64 / 500) % 2 == 0 {
                        g.fill(rect(x + cx, y + 3., 1.4, 18.), 0xe9e9e9, 0., 1.);
                    }
                }
                start = end + 1;
            }
            g.unclip();
            return;
        }
        let cursor = g.measure(&input.text[..input.cursor], 14.);
        if active {
            if cursor - input.offset > content.w - 3. {
                input.offset = (cursor - content.w + 3.).max(0.)
            }
            if cursor < input.offset {
                input.offset = cursor
            }
        } else {
            input.offset = 0.
        }
        let x = content.x - input.offset;
        g.clip(content);
        if input.text.is_empty() {
            g.text(tr(placeholder), content, 14., 0x777777, Left);
        } else {
            if active && input.cursor != input.anchor {
                let anchor = g.measure(&input.text[..input.anchor], 14.);
                g.fill(
                    rect(
                        x + cursor.min(anchor),
                        content.cy() - 10.,
                        (cursor - anchor).abs(),
                        20.,
                    ),
                    g.accent,
                    1.,
                    0.45,
                );
            }
            g.text(
                &input.text,
                rect(x, content.y, 65535., content.h),
                14.,
                0xe9e9e9,
                Left,
            );
        }
        if active && (blink as i64 / 500) % 2 == 0 {
            g.fill(
                rect(x + cursor, content.cy() - 9., 1.4, 18.),
                0xe9e9e9,
                0.,
                1.,
            );
        }
        g.unclip();
    }
    pub(super) fn begin_scroll(&mut self, g: &G, id: Scroll, b: Rect, total: f32) -> f32 {
        let scroll = self.scroll(id);
        scroll.area = b;
        scroll.limit = (total - b.h).max(0.);
        scroll.set(scroll.pos);
        let top = b.y - scroll.pos;
        self.push_clip(g, b);
        top
    }
    pub(super) fn end_scroll(&mut self, g: &G, id: Scroll) {
        self.pop_clip(g);
        let scroll = self.scroll(id);
        let b = scroll.area;
        if scroll.limit <= 0. || b.h <= 0. {
            scroll.bar = Rect::default();
            return;
        }
        let h = ((b.h - 5.) * b.h / (scroll.limit + b.h))
            .max(24.)
            .min(b.h - 4.);
        let y = b.y + 2. + (b.h - 4. - h) * (scroll.pos / scroll.limit);
        let thumb = rect(b.right() - 6., y, 5., h);
        scroll.bar = thumb;
        let k = self.react(A::Scroll(id), rect(thumb.x - 5., b.y, 11., b.h), "");
        g.fill(thumb, blend(0x555555, 0xa0a0a0, k), 2.5, 0.85);
    }
    pub(super) fn rows(&self, id: Scroll, height: f32, n: usize) -> std::ops::Range<usize> {
        let scroll = &self.scrolls[id as usize];
        let first = (scroll.pos / height).floor() as usize;
        let end = ((scroll.pos + scroll.area.h) / height).ceil() as usize;
        first.min(n)..end.min(n)
    }
    pub(super) fn modal_frame(&self, g: &G, b: Rect, title: &str) {
        g.shadow(b, 12., 1.);
        g.fill(b, 0x0e0e0e, 12., 1.);
        g.fill(rect(b.x, b.y, b.w, 50.), 0x0a0a0a, 12., 1.);
        g.fill(rect(b.x, b.y + 30., b.w, 20.), 0x0a0a0a, 0., 1.);
        g.stroke(b, 0x222222, 12., 0.85);
        g.text(
            tr(title),
            rect(b.x + 19., b.y, b.w - 74., 50.),
            16.,
            0xdfdfdf,
            Left,
        );
    }
    pub(super) fn modal(&mut self, g: &G, b: Rect, title: &str) {
        self.modal_frame(g, b, title);
        self.glyph(
            g,
            A::Back,
            rect(b.right() - 46., b.y + 9., 33., 32.),
            0xe711,
            "Close",
            false,
        );
    }
    pub(super) fn tabs(&mut self, g: &G, b: Rect, names: &[(&str, u32)]) {
        g.shadow(b, 10., 1.);
        g.fill(b, 0x0e0e0e, 10., 1.);
        g.fill(rect(b.x, b.y, b.w, 50.), 0x0a0a0a, 10., 1.);
        g.fill(rect(b.x, b.y + 30., b.w, 20.), 0x0a0a0a, 0., 1.);
        g.stroke(b, 0x232323, 10., 0.65);
        let width = (b.w - 16.) / names.len() as f32;
        let position = if self.panel.panel == Panel::Queue {
            self.queue_position()
        } else {
            self.panel.tab as f32
        };
        g.fill(
            rect(b.x + 15. + position * width, b.y + 48., width - 14., 2.),
            self.accent(),
            1.,
            1.,
        );
        for (i, &(caption, icon)) in names.iter().enumerate() {
            let area = rect(b.x + 8. + i as f32 * width, b.y, width, 50.);
            let active = self.panel.tab == i;
            let k = self.react(A::Tab(i), area, caption);
            let label = tr(caption);
            let extra = if icon > 0 { 24. } else { 0. };
            let text_w = g.measure(label, 12.).min(area.w - extra - 4.);
            let x = area.cx() - (text_w + extra) * 0.5;
            if icon != 0 {
                g.glyph(
                    icon,
                    rect(x, area.y, 18., area.h),
                    14.,
                    if active { self.accent() } else { 0x858585 },
                    1.,
                );
            }
            g.text(
                label,
                rect(x + extra - 1., area.y, text_w + 3., area.h),
                12.,
                if active {
                    0xffffff
                } else {
                    blend(0x999999, 0xeeeeee, k)
                },
                Center,
            );
        }
    }
    pub(super) fn choose(&mut self, anchor: Rect, rows: Vec<(String, A, bool)>, beside: bool) {
        if rows.is_empty() {
            return;
        }
        let current = rows.iter().position(|o| o.2).unwrap_or(0);
        let mut motion = Motion::default();
        motion.open(self.now, self.ms(245.));
        self.choice = Choice {
            anchor,
            options: rows,
            current,
            beside,
            motion,
            ..Choice::default()
        };
        self.scroll(Scroll::Choice).pos = 0.;
        self.dirty = true;
    }
    pub(super) fn draw_choice(&mut self, g: &G) {
        let a = self.choice.anchor;
        let n = self.choice.options.len();
        let width = if self.choice.beside {
            298.
        } else {
            a.w.max(180.)
        }
        .min(self.screen.w - 20.);
        let h = (n as f32 * 37. + 12.).min(385.).min(self.screen.h - 20.);
        let (x, y) = if self.choice.beside {
            (
                if a.right() + width + 15. <= self.screen.w {
                    a.right() + 8.
                } else {
                    a.x - width - 8.
                },
                a.y - 6.,
            )
        } else {
            (
                a.right() - width,
                if a.bottom() + h + 10. > self.screen.bottom() {
                    a.y - h - 5.
                } else {
                    a.bottom() + 5.
                },
            )
        };
        let b = rect(
            x.clamp(9., (self.screen.w - width - 9.).max(9.)),
            y.clamp(9., (self.screen.h - h - 9.).max(9.)),
            width,
            h,
        );
        self.choice.bounds = b;
        self.hit(A::Block, b, "");
        g.shadow(b, 9., 1.);
        g.fill(b, 0x1c1c1c, 8., 1.);
        g.stroke(b, 0x363636, 8., 1.);
        let start = self.begin_scroll(g, Scroll::Choice, b.pad(6.), n as f32 * 37.);
        for i in self.rows(Scroll::Choice, 37., n) {
            let row = rect(b.x + 6., start + i as f32 * 37., b.w - 12., 36.);
            let (ref name, key, on) = self.choice.options[i];
            let name = name.clone();
            let h = self.react(key, row, "");
            if self.choice.current == i || h > 0. {
                g.fill(row, 0x393939, 5., if h > 0. { h } else { 0.65 })
            }
            if on {
                g.check(rect(row.x, row.y, 25., row.h), self.accent(), 1.);
            }
            g.text(
                &name,
                rect(row.x + 26., row.y, row.w - 35., row.h),
                14.,
                if on { self.accent() } else { 0xd9d9d9 },
                Left,
            );
        }
        self.end_scroll(g, Scroll::Choice);
    }
}
