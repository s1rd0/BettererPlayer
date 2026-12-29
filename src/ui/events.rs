use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

impl App {
    pub(super) fn edited(&mut self, f: Field) {
        match f {
            Field::Name => {
                self.browser.overwrite = None;
                self.browser.selected.clear();
                self.browser.cursor = None
            }
            Field::Filter => {
                let filter = self.value(f).to_string();
                self.browser.filter(&filter);
                self.scroll(Scroll::Content).pos = 0.;
                if !self.browser.purpose.saving() {
                    self.edit(Field::Name).assign("", false)
                }
            }
            Field::PrefSearch | Field::HelpSearch => self.scroll(Scroll::Content).pos = 0.,
            Field::SideSearch => {
                self.filter_side();
                self.scroll(Scroll::Side).pos = 0.
            }
            _ => {}
        }
        self.blink = self.now;
        self.dirty = true;
    }
    pub fn character(&mut self, ch: char) {
        if self.field == Field::None || self.recording.is_some() || ch.is_control() {
            return;
        }
        self.edit(self.field).replace(ch.encode_utf8(&mut [0; 4]));
        self.edited(self.field);
    }
    fn edit_point(&mut self, g: &G, shift: bool) {
        let area = self.edit_box;
        let (x, y) = self.mouse;
        let f = self.field;
        let input = self.edit(f);
        let (mut start, mut end) = (0, input.text.len());
        let mut offset = input.offset;
        if f == Field::Url {
            let cursor_line = input.text[..input.cursor]
                .bytes()
                .filter(|&c| c == b'\n')
                .count();
            let scroll = (cursor_line + 1).saturating_sub((area.h / 24.).floor().max(1.) as usize);
            let line = ((y - area.y - 4.) / 24.).max(0.) as usize + scroll;
            for _ in 0..line {
                if let Some(i) = input.text[start..].find('\n') {
                    start += i + 1
                } else {
                    break;
                }
            }
            end = input.text[start..].find('\n').map_or(end, |i| start + i);
            if line == cursor_line {
                offset = (g.measure(&input.text[start..input.cursor], 14.) - area.w + 4.).max(0.)
            }
        }
        let text = &input.text[start..end];
        let v = x - area.x + offset;
        let indices: Vec<_> = text
            .char_indices()
            .map(|(i, _)| i)
            .chain([text.len()])
            .collect();
        let width = |i: usize| g.measure(&text[..indices[i]], 14.);
        let (mut lo, mut hi) = (0, indices.len() - 1);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if width(mid) < v {
                lo = mid + 1
            } else {
                hi = mid
            }
        }
        if lo > 0 && v < (width(lo) + width(lo - 1)) * 0.5 {
            lo -= 1
        }
        input.move_to(start + indices[lo], shift);
        self.blink = self.now;
        self.dirty = true;
    }
    fn edit_key(&mut self, key: u16, m: Modifiers, hwnd: usize) {
        let f = self.field;
        let e = self.edit(f);
        match key {
            VK_A if m.ctrl => {
                e.anchor = 0;
                e.cursor = e.text.len()
            }
            VK_C | VK_X if m.ctrl => {
                if !e.range().is_empty()
                    && crate::window::copy(hwnd, &e.text[e.range()])
                    && key == VK_X
                {
                    e.replace("");
                    self.edited(f)
                }
            }
            VK_V if m.ctrl => {
                if let Some(text) = crate::window::paste(hwnd) {
                    e.replace_text(&text, f == Field::Url);
                    self.edited(f)
                }
            }
            VK_HOME => e.move_to(0, m.shift),
            VK_END => e.move_to(e.text.len(), m.shift),
            VK_LEFT | VK_RIGHT => {
                let right = key == VK_RIGHT;
                let index = if !m.shift && e.anchor != e.cursor {
                    if right {
                        e.range().end
                    } else {
                        e.range().start
                    }
                } else {
                    e.step(right, m.ctrl)
                };
                e.move_to(index, m.shift);
            }
            VK_BACK | VK_DELETE => {
                if e.cursor == e.anchor {
                    e.move_to(e.step(key == VK_DELETE, m.ctrl), true)
                }
                e.replace("");
                self.edited(f);
            }
            _ => {}
        }
        self.blink = self.now;
        self.dirty = true
    }
    fn enter(&mut self, g: &G) {
        let key = match self.panel.panel {
            Panel::Browse => A::Accept,
            Panel::Jump => A::JumpTo,
            Panel::Network => A::Stream,
            Panel::Capture => A::CaptureStart,
            Panel::Disc => A::DiscStart,
            Panel::Convert => A::Export,
            Panel::Confirm => A::Confirm,
            Panel::Match => A::ApproveMatch,
            Panel::Playlist => A::CreatePlaylist,
            Panel::Onboard => {
                if self.panel.tab == 0 {
                    A::Welcome(1)
                } else {
                    A::Skip
                }
            }
            Panel::Help | Panel::About | Panel::Info => A::Close,
            _ => A::None,
        };
        if key != A::None {
            self.action(g, key, self.find(key))
        }
    }
    fn key_focus(&mut self, back: bool) {
        let mut list = vec![];
        for hit in &self.hits {
            if self.panel.panel != Panel::None && hit.key == A::Block && hit.b == self.panel.bounds
            {
                list.clear()
            }
            if hit.keyboard {
                list.push(hit.key)
            }
        }
        if list.is_empty() {
            return;
        }
        let current = if self.field != Field::None {
            A::Edit(self.field)
        } else {
            self.focus
        };
        let index = list.iter().position(|k| *k == current).map_or(
            if back { list.len() - 1 } else { 0 },
            |i| {
                if back {
                    (i + list.len() - 1) % list.len()
                } else {
                    (i + 1) % list.len()
                }
            },
        );
        self.field = Field::None;
        self.keyboard = true;
        self.focus = list[index];
        if let A::Edit(f) = self.focus {
            self.focus_edit(f);
            let input = self.edit(f);
            input.anchor = 0;
            input.cursor = input.text.len()
        }
        self.dirty = true
    }
    pub fn key(&mut self, g: &G, key: u16, m: Modifiers, repeat: bool, hwnd: usize) {
        self.last_activity = self.now;
        self.held_mods = m;
        self.dirty = true;
        if let Some(i) = self.recording {
            if key == VK_ESCAPE {
                self.recording = None;
                return;
            }
            if matches!(key, VK_SHIFT | VK_CONTROL | VK_MENU | VK_LWIN | VK_RWIN) {
                return;
            }
            if m.alt && key == VK_F4 || matches!(key, VK_TAB | VK_RETURN) {
                self.notify(tr("Choose a different shortcut."));
                return;
            }
            let code = if key == VK_DELETE { 0 } else { m.packed(key) };
            if let Some(j) = self
                .keys
                .iter()
                .enumerate()
                .position(|(idx, &v)| idx != i && code != 0 && v == code)
            {
                self.notify(format!(
                    "{}{}",
                    tr("Shortcut in use   ·   "),
                    tr(keys::KEYS[j].1)
                ));
                return;
            }
            self.keys[i] = code;
            self.keys_dirty = true;
            self.recording = None;
            self.change();
            return;
        }
        // AltGr arrives as Ctrl+Alt. Keep Polish input out of shortcut handling.
        if self.field != Field::None && m.ctrl && m.alt {
            return;
        }
        if key == VK_ESCAPE {
            if !self.choice.options.is_empty() {
                self.choice = Choice::default()
            } else if self.field == Field::Path {
                let name = self.browser.directory.display().to_string();
                self.edit(Field::Path).assign(name, false);
                self.field = Field::None;
                self.focus = A::None
            } else if self.field == Field::SideSearch {
                self.side.search = false;
                self.edit(Field::SideSearch).assign("", false);
                self.filter_side();
                self.field = Field::None
            } else if self.panel.panel != Panel::None {
                self.back()
            } else if self.side.open {
                self.toggle_side(false)
            } else if self.mini {
                self.ops.push(WindowOp::Mini)
            } else if self.full {
                self.ops.push(WindowOp::Fullscreen)
            }
            return;
        }
        if !self.choice.options.is_empty() {
            let n = self.choice.options.len();
            if matches!(key, VK_UP | VK_DOWN | VK_TAB) {
                let back = key == VK_UP || key == VK_TAB && m.shift;
                let idx = (self.choice.current + if back { n - 1 } else { 1 }) % n;
                self.choice.current = idx;
                self.scroll(Scroll::Choice).reveal(idx as f32 * 37., 37.);
            } else if key == VK_RETURN {
                let action = self.choice.options[self.choice.current].1;
                self.action(g, action, self.choice.anchor)
            }
            return;
        }
        if key == VK_TAB {
            self.key_focus(m.shift);
            return;
        }
        if self.panel.panel == Panel::Browse {
            if (m.ctrl && key == VK_L) || (m.alt && key == VK_D) || key == VK_F6 {
                self.action(g, A::Edit(Field::Path), Rect::default());
                return;
            }
            if m.alt && matches!(key, VK_LEFT | VK_RIGHT | VK_UP) {
                self.action(
                    g,
                    if key == VK_UP {
                        A::Parent
                    } else {
                        A::Dir(if key == VK_LEFT { -1 } else { 1 })
                    },
                    Rect::default(),
                );
                return;
            }
        }
        if m.ctrl && key == VK_F {
            let field = match self.panel.panel {
                Panel::Browse => Field::Filter,
                Panel::Prefs => Field::PrefSearch,
                Panel::Help => Field::HelpSearch,
                Panel::None if self.side.open => {
                    self.side.search = true;
                    Field::SideSearch
                }
                _ => Field::None,
            };
            if field != Field::None {
                self.focus_edit(field);
                return;
            }
        }
        if self.field != Field::None {
            if key == VK_RETURN {
                match self.field {
                    Field::Url if !m.ctrl => {
                        self.edit(Field::Url).replace_text("\n", true);
                        self.edited(Field::Url)
                    }
                    Field::MarkName => self.action(g, A::AddMark, Rect::default()),
                    Field::Filter if self.browser.visible.len() == 1 => {
                        self.select_file(g, 0, Modifiers::default(), true)
                    }
                    Field::PrefSearch | Field::HelpSearch | Field::SideSearch | Field::Filter => {
                        self.field = Field::None
                    }
                    _ => self.enter(g),
                }
            } else {
                self.edit_key(key, m, hwnd)
            }
            return;
        }
        if self.keyboard && self.focus != A::None {
            if matches!(key, VK_RETURN | VK_SPACE) {
                if let A::File(i) = self.focus {
                    self.select_file(g, i, m, true)
                } else {
                    self.action(g, self.focus, self.find(self.focus))
                }
                return;
            }
            if let A::Slider(p, step) = self.focus
                && matches!(key, VK_LEFT | VK_RIGHT)
            {
                self.setting(p, self.prefs[p] + if key == VK_LEFT { -step } else { step });
                return;
            }
        }
        if self.panel.panel == Panel::Browse {
            if key == VK_BACK {
                self.action(g, A::Parent, Rect::default());
                return;
            }
            if m.ctrl
                && key == VK_A
                && matches!(
                    self.browser.purpose,
                    Purpose::Media | Purpose::Enqueue | Purpose::Subtitle
                )
            {
                self.browser.selected = self
                    .browser
                    .visible
                    .iter()
                    .enumerate()
                    .filter(|&(_, &j)| self.browser.files[j].kind != FileType::Directory)
                    .map(|(i, _)| i)
                    .collect();
                return;
            }
            let n = self.browser.visible.len();
            if matches!(key, VK_UP | VK_DOWN | VK_HOME | VK_END) && n > 0 {
                let index = match key {
                    VK_HOME => 0,
                    VK_END => n - 1,
                    VK_UP => self.browser.cursor.unwrap_or(0).saturating_sub(1),
                    _ => self.browser.cursor.map_or(0, |i| (i + 1).min(n - 1)),
                };
                self.keyboard = true;
                self.select_file(g, index, m, false);
                self.focus = A::File(index);
                return;
            }
        }
        if self.panel.panel != Panel::None && matches!(key, VK_PRIOR | VK_NEXT) {
            let id = if self.panel.panel == Panel::Menu {
                Scroll::Popup
            } else {
                Scroll::Content
            };
            let bar = self.scroll(id);
            bar.set(bar.pos + bar.area.h * if key == VK_PRIOR { -0.86 } else { 0.86 });
            return;
        }
        if self.panel.panel.modal() {
            if key == VK_RETURN {
                self.enter(g)
            }
            return;
        }
        if key == VK_RETURN && m.alt || key == VK_F11 {
            self.ops.push(WindowOp::Fullscreen);
            return;
        }
        if key == VK_DELETE
            && self.panel.panel == Panel::Queue
            && let Some(i) = self.queue.index
        {
            self.remove(i);
            return;
        }
        if self.prefs.on(P::Shortcuts) || matches!(key, VK_F1 | VK_P | VK_O) {
            let code = m.packed(key);
            if let Some(i) = self.keys.iter().position(|&k| k == code && code != 0) {
                let action = keys::KEYS[i].3;
                if !repeat || matches!(action, A::Shortcut(_)) {
                    self.action(g, action, self.find(action))
                }
            }
        }
    }

    fn slide(&mut self, hit: &Hit, x: f32, y: f32, commit: bool) -> bool {
        let b = hit.b;
        let frac = |pad: f32| ((x - b.x - pad) / (b.w - pad * 2.).max(1.)).clamp(0., 1.);
        match hit.key {
            A::Seek | A::MiniSeek => {
                self.display_time = (frac(if hit.key == A::Seek { 6. } else { 2. })
                    * self.state.length as f32) as i64;
                if commit || self.now + 980. >= self.pending_until {
                    self.seek(self.display_time)
                }
            }
            A::Volume => self.volume(
                (frac(2.) * if self.prefs.on(P::Boost) { 200. } else { 100. }).round() as i32,
                false,
            ),
            A::Scroll(id) => {
                let grab = self.scroll_grab;
                let sc = self.scroll(id);
                sc.set(
                    sc.limit * (y - grab - sc.area.y - 2.) / (sc.area.h - sc.bar.h - 4.).max(1.),
                );
            }
            A::EqBand(i) => {
                let gain = ((b.cy() - y) / (b.h * 0.5 - 5.).max(1.) * 200.)
                    .round()
                    .clamp(-200., 200.) as i32;
                if i == 0 {
                    self.prefs.set(P::EqGain, gain)
                } else {
                    self.prefs.eq[i - 1] = gain
                }
                self.eq_preset = None;
                self.prefs.set(P::EqOn, 1);
                self.configure(P::EqOn);
                self.change()
            }
            A::Slider(p, step) => {
                let (lo, hi) = p.range();
                let t = frac(6.);
                let value = if t >= 1. {
                    hi
                } else {
                    lo + ((hi - lo) as f32 * t / step as f32).round() as i32 * step
                };
                if value != self.prefs[p] || commit {
                    self.setting(p, value)
                }
            }
            _ => return false,
        }
        self.dirty = true;
        true
    }
    pub fn pointer(&mut self, g: &G, x: f32, y: f32) {
        if (x, y) == self.mouse {
            return;
        }
        self.mouse = (x, y);
        self.last_activity = self.now;
        self.keyboard = false;
        self.focus = A::None;
        let hit = self.hit_at(x, y);
        if self.hot != hit.key {
            self.hot = hit.key;
            self.hot_since = self.now;
            self.dirty = true;
        }
        let pressed = self.pressed.clone();
        if pressed.key != A::None {
            self.slide(&pressed, x, y, false);
            if (self.down.0 - x).hypot(self.down.1 - y) > 4. {
                if matches!(pressed.key, A::Edit(_)) && self.field != Field::None {
                    self.edit_point(g, true)
                }
                if matches!(pressed.key, A::Drag(_)) && !self.queue.items.is_empty() {
                    let len = self.queue.items.len();
                    let sc = self.scroll(Scroll::Content);
                    if y < sc.area.y + 12. {
                        sc.set(sc.pos - 8.)
                    }
                    if y > sc.area.bottom() - 12. {
                        sc.set(sc.pos + 8.)
                    }
                    self.drag_target =
                        Some((((y - sc.area.y + sc.pos) / 46.).floor() as usize).min(len - 1));
                }
            }
        }
        if matches!(
            self.hot,
            A::Seek | A::Volume | A::QueueItem(_) | A::SideItem(_)
        ) || self.bar_hidden
            || self.mini
            || self.side.expanded
            || pressed.key != A::None
        {
            self.dirty = true
        }
    }
    pub fn mouse_down(&mut self, g: &G, x: f32, y: f32, m: Modifiers, double: bool) {
        self.last_activity = self.now;
        self.mouse = (x, y);
        self.down = (x, y);
        self.held_mods = m;
        self.dirty = true;
        self.keyboard = false;
        self.focus = A::None;
        self.drag_target = None;
        self.pressed = Hit::default();
        let hit = self.hit_at(x, y);
        if !self.choice.options.is_empty() && !self.choice.bounds.inside(x, y) {
            self.choice = Choice::default();
            return;
        }
        if self.panel.panel != Panel::None
            && !self.panel.closing
            && !self.panel.bounds.inside(x, y)
            && self.choice.options.is_empty()
        {
            if self.panel.panel.modal() {
                return;
            }
            if !matches!(
                hit.key,
                A::Show(Panel::Menu | Panel::Quick | Panel::Tracks | Panel::Queue, _)
            ) {
                self.hide(false);
                if matches!(hit.key, A::Video | A::None) {
                    return;
                }
            }
        }
        if !(matches!(hit.key, A::Edit(_)) || self.field == Field::Path && hit.key == A::Accept) {
            self.field = Field::None
        }
        if !matches!(hit.key, A::EditKey(_)) {
            self.recording = None
        }
        if double {
            match hit.key {
                A::Video if self.prefs.on(P::DblFull) => {
                    self.click_deadline = 0.;
                    self.ops.push(WindowOp::Fullscreen);
                    return;
                }
                A::File(i) => {
                    self.select_file(g, i, m, true);
                    return;
                }
                A::Edit(f) => {
                    self.focus_edit(f);
                    let input = self.edit(f);
                    input.anchor = 0;
                    input.cursor = input.text.len();
                    return;
                }
                A::Slider(p, _) => {
                    self.setting(p, p.spec().1);
                    return;
                }
                A::EqBand(_) => {
                    self.slide(&hit, x, hit.b.cy(), true);
                    return;
                }
                _ => {}
            }
        }
        if let A::Edit(f) = hit.key {
            let active = self.field == f;
            self.focus_edit(f);
            let pad = if matches!(
                f,
                Field::Filter | Field::SideSearch | Field::HelpSearch | Field::PrefSearch
            ) {
                36.
            } else {
                12.
            };
            self.edit_box = rect(
                hit.b.x + pad,
                hit.b.y + 2.,
                hit.b.w - pad - 12.,
                hit.b.h - 4.,
            );
            if f == Field::Path && !active {
                let input = self.edit(f);
                input.anchor = 0;
                input.cursor = input.text.len()
            } else {
                self.edit_point(g, m.shift && active)
            }
        }
        if let A::Scroll(id) = hit.key {
            let bar = self.scrolls[id as usize].bar;
            self.scroll_grab = if y >= bar.y && y < bar.bottom() {
                y - bar.y
            } else {
                bar.h * 0.5
            };
        }
        self.slide(&hit, x, y, false);
        self.pressed = hit;
    }
    pub fn mouse_up(&mut self, g: &G, x: f32, y: f32) {
        self.mouse = (x, y);
        self.last_activity = self.now;
        self.dirty = true;
        let hit = std::mem::take(&mut self.pressed);
        let dest = self.drag_target.take();
        if hit.key == A::None || self.slide(&hit, x, y, true) {
            return;
        }
        if let (A::Drag(i), Some(to)) = (hit.key, dest) {
            self.queue.reorder(i, to);
            self.change();
            return;
        }
        if !hit.b.inside(x, y) || self.hit_at(x, y).key != hit.key {
            return;
        }
        match hit.key {
            A::Edit(_) => {}
            A::Video if self.prefs.on(P::ClickPause) => {
                if self.prefs.on(P::DblFull) {
                    self.click_deadline = self.now + 270.
                } else {
                    self.toggle_play()
                }
            }
            key => self.action(g, key, hit.b),
        }
    }
    pub fn wheel(&mut self, delta: f32, x: f32, y: f32, m: Modifiers) {
        self.last_activity = self.now;
        self.keyboard = false;
        self.focus = A::None;
        self.dirty = true;
        let hit = self.hit_at(x, y);
        if self.choice.options.is_empty() {
            if let A::Slider(p, step) = hit.key
                && m.ctrl
            {
                self.setting(p, self.prefs[p] + (delta * step as f32) as i32);
                return;
            }
            if hit.key == A::Volume {
                self.volume(
                    self.prefs[P::Volume] + (delta * self.prefs[P::VolumeStep] as f32) as i32,
                    false,
                );
                return;
            }
        }
        for id in [
            Scroll::Choice,
            Scroll::Content,
            Scroll::Left,
            Scroll::Places,
            Scroll::Popup,
            Scroll::Side,
        ] {
            if !self.choice.options.is_empty() && id != Scroll::Choice {
                continue;
            }
            let sc = self.scroll(id);
            if sc.area.inside(x, y) {
                sc.set(sc.pos - delta * 81.);
                return;
            }
        }
        if self.panel.panel != Panel::None || !self.choice.options.is_empty() {
            return;
        }
        let d = if self.prefs.on(P::WheelInvert) {
            -delta
        } else {
            delta
        };
        if m.ctrl {
            self.setting(P::Zoom, self.prefs[P::Zoom] + (5. * d) as i32);
            self.osd(format!("{} %", self.prefs[P::Zoom]));
        } else {
            match self.prefs[P::Wheel] {
                1 => self.volume(
                    self.prefs[P::Volume] + (d * self.prefs[P::VolumeStep] as f32) as i32,
                    true,
                ),
                2 => self.seek(self.display_time + (d * self.prefs[P::Skip] as f32 * 1000.) as i64),
                _ => {}
            }
        }
    }
    pub fn context(&mut self, x: f32, y: f32) {
        if self.panel.panel.modal() {
            return;
        }
        self.mouse = (x, y);
        self.field = Field::None;
        let hit = self.hit_at(x, y);
        if let A::SideItem(i) = hit.key {
            self.side_options(i, rect(x, y, 190., 1.));
            return;
        }
        if self
            .queue
            .current()
            .is_some_and(|item| files::disc_url(&item.path))
        {
            let mut rows: Vec<_> = ["Activate", "Up", "Down", "Left", "Right", "Menu"]
                .into_iter()
                .enumerate()
                .map(|(i, s)| (tr(s).to_string(), A::Navigate(i as u32), false))
                .collect();
            for i in 0..self.state.details.titles.min(100) {
                rows.push((
                    format!("{} {}", tr("Title"), i + 1),
                    A::Title(i),
                    i == self.state.title,
                ))
            }
            self.choose(rect(x, y, 160., 1.), rows, false);
        } else {
            self.show(Panel::Menu, 0, rect(x, y, 12., 1.))
        }
    }
    pub fn leave(&mut self) {
        self.hot = A::None;
        self.mouse = (-100., -100.);
        self.dirty = true;
    }
    pub fn cancel_drag(&mut self) {
        self.pressed = Hit::default();
        self.drag_target = None;
        self.dirty = true;
    }
    pub fn hint_cursor(&self) -> u8 {
        if self.bar_hidden && self.hot == A::Video {
            0
        } else if matches!(self.hot, A::Edit(_)) {
            2
        } else if matches!(self.hot, A::None | A::Block | A::Video) {
            1
        } else {
            3
        }
    }
    pub fn caption(&self, x: f32, y: f32) -> bool {
        !self.full
            && self.panel.panel == Panel::None
            && self.choice.options.is_empty()
            && ((y < 40. && !self.bar_hidden && self.hit_at(x, y).key == A::None)
                || (self.mini && self.hit_at(x, y).key == A::Video))
    }
}
