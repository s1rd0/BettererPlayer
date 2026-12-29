use super::*;

fn heading(p: Purpose) -> &'static str {
    match p {
        Purpose::Media => "Open media file",
        Purpose::Enqueue => "Add to queue",
        Purpose::Folder => "Open folder",
        Purpose::MediaRoot | Purpose::Library => "Choose library folder",
        Purpose::Subtitle => "Add subtitles",
        Purpose::SubFolder => "Match subtitles to queue",
        Purpose::Audio => "Add audio track",
        Purpose::Playlist => "Load playlist",
        Purpose::SavePlaylist => "Save playlist",
        Purpose::SaveSnapshot => "Save video snapshot",
        Purpose::ConvertSource => "Choose input file",
        Purpose::ConvertDest => "Choose output file",
    }
}
pub(super) fn size_text(size: u64) -> String {
    match size {
        0..=1023 => format!("{size} B"),
        1024..=1048575 => format!("{} KB", size / 1024),
        1048576..=1073741823 => format!("{:.1} MB", size as f64 / 1048576.),
        _ => format!("{:.1} GB", size as f64 / 1073741824.),
    }
}
fn expanded(text: &str) -> String {
    let mut out = String::new();
    let mut tail = text;
    while let Some((head, rest)) = tail.split_once('%') {
        out.push_str(head);
        let Some((key, end)) = rest.split_once('%') else {
            out.push('%');
            tail = rest;
            break;
        };
        out.push_str(&std::env::var(key).unwrap_or_else(|_| format!("%{key}%")));
        tail = end;
    }
    out.push_str(tail);
    out
}
impl App {
    pub(super) fn browse(&mut self, purpose: Purpose, origin: Rect) {
        self.back = match self.panel.panel {
            Panel::Menu | Panel::None | Panel::Browse => None,
            p => Some((p, self.panel.tab)),
        };
        let mut initial = if self.browser.directory.as_os_str().is_empty() {
            self.root(false)
        } else {
            self.browser.directory.clone()
        };
        if matches!(
            purpose,
            Purpose::Subtitle | Purpose::Audio | Purpose::SubFolder | Purpose::Media
        ) && let Some(item) = self.queue.current()
            && !is_url(&item.path)
            && let Some(parent) = Path::new(&item.path).parent()
        {
            initial = parent.to_owned();
        }
        let name = match purpose {
            Purpose::SavePlaylist => tr("My playlist.m3u8").to_string(),
            Purpose::ConvertDest => {
                if let Some(dir) = self.conversion.source.parent() {
                    initial = dir.to_owned()
                }
                format!(
                    "{}{}.{}",
                    files::stem(&self.conversion.source.display().to_string()),
                    tr(" - converted"),
                    self.export_extension()
                )
            }
            Purpose::SaveSnapshot => {
                initial = self.location.pictures.clone();
                format!(
                    "{}{}.png",
                    tr("Snapshot "),
                    timestamp(self.display_time, true).replace(':', "-")
                )
            }
            Purpose::MediaRoot | Purpose::Library => {
                initial = self.root(self.browser.root == 1);
                String::new()
            }
            _ => String::new(),
        };
        if !initial.is_dir() {
            initial = std::env::var_os("USERPROFILE")
                .map(PathBuf::from)
                .unwrap_or_default()
        }
        self.browser.history.clear();
        self.browser.point = 0;
        self.browser.purpose = purpose;
        self.browser.all = false;
        self.browser.overwrite = None;
        for i in 0..2 {
            let path = self.root(i != 0);
            if let Some(row) = self.browser.places.get_mut(i) {
                row.1 = path;
            }
        }
        self.show(Panel::Browse, 0, origin);
        self.go_folder(initial, true);
        self.edit(Field::Name).assign(name, true);
        if purpose.saving() {
            self.focus_edit(Field::Name)
        }
    }
    pub(super) fn go_folder(&mut self, dir: PathBuf, add: bool) {
        self.edit(Field::Path)
            .assign(dir.display().to_string(), false);
        self.browser.navigate(dir, add);
        self.edit(Field::Filter).assign("", false);
        if !self.browser.purpose.saving() {
            self.edit(Field::Name).assign("", false)
        }
        self.field = Field::None;
        self.focus = A::None;
        self.scroll(Scroll::Content).pos = 0.;
        self.dirty = true;
    }
    pub(super) fn read_folder(&mut self, dir: PathBuf, purpose: Purpose) {
        self.transfer.path = dir.clone();
        self.transfer.purpose = Some(purpose);
        self.transfer.reader.request(Listing {
            dir,
            recursive: self.prefs.on(P::SubFolders),
            media_only: purpose != Purpose::SubFolder,
            purpose: if purpose == Purpose::SubFolder {
                Purpose::Subtitle
            } else {
                Purpose::Media
            },
            ..Listing::default()
        });
    }
    pub(super) fn receive_listings(&mut self) {
        if let Some(list) = self.browser.reader.poll() {
            self.browser.pending = false;
            self.browser.error = if list.limited {
                tr("Showing the first 30,000 items.").into()
            } else {
                list.error
            };
            self.browser.files = list.files;
            let filter = self.value(Field::Filter).to_string();
            self.browser.filter(&filter);
            self.dirty = true;
        }
        if let Some(list) = self.side.reader.poll() {
            self.side.busy = false;
            if !list.error.is_empty() {
                self.notify(list.error)
            }
            self.side.files = list
                .files
                .into_iter()
                .filter(|r| match self.side.nav {
                    Nav::Music => r.kind == FileType::Sound,
                    Nav::Videos => r.kind == FileType::Video,
                    Nav::Lists => r.kind == FileType::Playlist,
                    _ => r.kind.playable(),
                })
                .map(|r| r.path)
                .collect();
            self.filter_side();
            self.dirty = true;
        }
        if let Some(list) = self.transfer.reader.poll() {
            let purpose = self.transfer.purpose.take();
            if !list.error.is_empty() {
                self.notify(list.error);
                return;
            }
            if purpose == Some(Purpose::SubFolder) {
                let names: Vec<_> = list
                    .files
                    .into_iter()
                    .filter(|f| f.kind == FileType::Subtitle)
                    .map(|r| r.path)
                    .collect();
                let mut sample = Queue::default();
                sample.add(self.queue.paths());
                sample.match_subtitles(&names);
                self.transfer.matches = sample
                    .items
                    .into_iter()
                    .enumerate()
                    .filter_map(|(i, f)| f.subtitles.into_iter().next().map(|name| (i, name, true)))
                    .collect();
                self.show(Panel::Match, 0, Rect::default());
            } else {
                self.enqueue(
                    list.files.into_iter().map(|r| r.path).collect(),
                    purpose == Some(Purpose::Enqueue),
                    false,
                )
            }
            self.dirty = true;
        }
    }
    pub(super) fn select_file(&mut self, g: &G, i: usize, mods: Modifiers, open: bool) {
        let Some(&j) = self.browser.visible.get(i) else {
            return;
        };
        if open && self.browser.files[j].kind == FileType::Directory {
            self.go_folder(self.browser.files[j].path.clone().into(), true);
            return;
        }
        self.browser.select(i, mods.ctrl, mods.shift);
        self.browser.overwrite = None;
        self.field = Field::None;
        if self.browser.selected.len() == 1
            && let Some(&index) = self.browser.selected.first()
        {
            let row = &self.browser.files[self.browser.visible[index]];
            if row.kind != FileType::Directory {
                let name = row.name.clone();
                self.edit(Field::Name).assign(name, false)
            } else if !self.browser.purpose.saving() {
                self.edit(Field::Name).assign("", false)
            }
        } else if !self.browser.purpose.saving() {
            self.edit(Field::Name).assign("", false)
        }
        self.scroll(Scroll::Content).reveal(i as f32 * 40., 40.);
        self.dirty = true;
        if open {
            self.accept(g)
        }
    }
    pub(super) fn export_extension(&self) -> &'static str {
        ["mp4", "mp3", "wav"][self.conversion.format as usize]
    }
    pub(super) fn accept(&mut self, g: &G) {
        let purpose = self.browser.purpose;
        let mut dir = self.browser.directory.clone();
        if self.field == Field::Path {
            let entry = expanded(self.value(Field::Path).trim().trim_matches('"'));
            if entry.is_empty() {
                self.go_folder(PathBuf::new(), true);
                return;
            }
            let path = dir.join(entry);
            let path = std::path::absolute(&path).unwrap_or(path);
            if path.is_file() && !purpose.folders() {
                self.edit(Field::Name)
                    .assign(path.display().to_string(), false);
                self.browser.selected.clear();
                self.field = Field::Name;
            } else {
                self.go_folder(path, true);
                return;
            }
        }
        if self.browser.selected.len() == 1
            && let Some(&index) = self.browser.selected.first()
        {
            let file = &self.browser.files[self.browser.visible[index]];
            if file.kind == FileType::Directory {
                if purpose.folders() {
                    dir = PathBuf::from(&file.path)
                } else {
                    self.go_folder(PathBuf::from(&file.path), true);
                    return;
                }
            }
        }
        if purpose.folders() {
            if !dir.is_dir() {
                self.notify(tr("Choose a folder."));
                return;
            }
            if matches!(purpose, Purpose::MediaRoot | Purpose::Library) {
                let index = self.browser.root.min(1);
                while self.prefs.directories.len() <= index {
                    self.prefs.directories.push(
                        self.root(self.prefs.directories.len() == 1)
                            .display()
                            .to_string(),
                    )
                }
                self.prefs.directories[index] = dir.display().to_string();
                if self.side.open {
                    self.load_nav()
                }
                self.change();
                self.back()
            } else {
                self.hide(true);
                self.read_folder(dir, purpose)
            }
            return;
        }
        let name = self.value(Field::Name).trim().trim_matches('"');
        if purpose.saving() {
            if name.is_empty() {
                self.focus_edit(Field::Name);
                return;
            }
            let mut path = dir.join(name);
            if !path.is_absolute() || path.is_dir() {
                self.notify(tr("Choose a file name."));
                return;
            }
            let ext = match purpose {
                Purpose::SavePlaylist => "m3u8",
                Purpose::SaveSnapshot => "png",
                _ => self.export_extension(),
            };
            if files::extension(&path) != ext {
                path.set_extension(ext);
            }
            if purpose == Purpose::ConvertDest {
                if path.exists() {
                    self.notify(tr("Choose an input file and a new output file name."));
                    return;
                }
                self.conversion.output = path;
                self.back();
                return;
            }
            let replace = self.browser.overwrite.as_ref() == Some(&path);
            if path.exists() && !replace {
                self.browser.overwrite = Some(path.clone());
                self.confirm(
                    "Replace file?",
                    &path.display().to_string(),
                    "Replace",
                    A::Accept,
                );
                return;
            }
            let result = if purpose == Purpose::SaveSnapshot {
                g.snapshot(&path, replace)
            } else {
                files::save(&path, &self.queue.paths(), replace).map_err(Into::into)
            };
            self.browser.overwrite = None;
            if let Err(e) = result {
                self.notify(e.to_string());
                return;
            }
            self.back();
            self.notify(path.display().to_string());
            return;
        }
        let mut files = vec![];
        if !self.browser.selected.is_empty() {
            for &i in &self.browser.selected {
                let file = &self.browser.files[self.browser.visible[i]];
                if file.kind != FileType::Directory {
                    files.push(file.path.clone())
                }
            }
        } else if !name.is_empty() {
            let path = dir.join(name);
            if path.is_dir() {
                self.go_folder(path, true);
                return;
            }
            if !path.is_file() {
                self.notify(tr("Could not load the file."));
                return;
            }
            files.push(path.display().to_string());
        }
        if files.is_empty() {
            self.notify(tr("No media found."));
            return;
        }
        match purpose {
            Purpose::Subtitle | Purpose::Audio => {
                self.back();
                for path in files {
                    self.attach(
                        path,
                        if purpose == Purpose::Subtitle {
                            Kind::Sub
                        } else {
                            Kind::Audio
                        },
                    )
                }
            }
            Purpose::ConvertSource => {
                self.conversion.source = PathBuf::from(&files[0]);
                self.conversion.output.clear();
                self.back();
            }
            Purpose::Enqueue => {
                if self.back.is_some_and(|(p, _)| p == Panel::Playlist) {
                    self.playlist.extend(files)
                } else {
                    self.open_files(files, true)
                }
                self.back()
            }
            _ => {
                self.hide(true);
                self.open_files(files, false);
            }
        }
    }

    pub(super) fn browser_view(&mut self, g: &G, b: Rect) {
        let purpose = self.browser.purpose;
        self.modal(g, b, heading(purpose));
        g.fill(rect(b.x + 1., b.y + 49., b.w - 2., 47.), 0x0a0a0a, 0., 1.);
        let y = b.y + 54.;
        for (i, (cmd, icon, hint, enabled)) in [
            (A::Dir(-1), 0xe72b, "Back", self.browser.point > 0),
            (
                A::Dir(1),
                0xe72a,
                "Forward",
                self.browser.point + 1 < self.browser.history.len(),
            ),
            (
                A::Parent,
                0xe74a,
                "Up",
                !self.browser.directory.as_os_str().is_empty(),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            self.glyph(
                g,
                if enabled { cmd } else { A::None },
                rect(b.x + 10. + i as f32 * 36., y, 34., 34.),
                icon,
                hint,
                false,
            );
        }
        let search_w = (b.w * 0.215).clamp(150., 212.);
        let path = rect(b.x + 124., y, b.w - 145. - search_w, 34.);
        if self.field == Field::Path {
            self.edit_field(g, Field::Path, path, "Folder path", false)
        } else {
            self.hit(A::Edit(Field::Path), path, "Edit path");
            g.fill(path, 0x0a0a0a, 5., 1.);
            g.stroke(path, 0x1a1a1a, 5., 1.);
            g.glyph(
                0xe8b7,
                rect(path.x + 4., path.y, 29., path.h),
                16.,
                0xa0a0a0,
                1.,
            );
            g.glyph(
                0xe70f,
                rect(path.right() - 28., path.y, 24., path.h),
                12.,
                0x797979,
                1.,
            );
            let mut x = path.x + 36.;
            let mut start = self.browser.trail.len().saturating_sub(1);
            let mut w = 0.;
            for (i, (name, _)) in self.browser.trail.iter().enumerate().rev() {
                w += g.measure(tr(name), 14.) + 24.;
                if w > path.w - 55. {
                    break;
                }
                start = i;
            }
            for i in start..self.browser.trail.len() {
                let name = tr(&self.browser.trail[i].0).to_string();
                let width = (g.measure(&name, 14.) + 8.).min(path.right() - x - 28.);
                let item = rect(x, y, width, 34.);
                let k = self.react(A::Crumb(i), item, &name);
                g.text(
                    &name,
                    item,
                    14.,
                    blend(g.theme(0xe9e9e9), g.accent, k),
                    Center,
                );
                x += width;
                if i + 1 < self.browser.trail.len() {
                    g.glyph(0xe76c, rect(x, y, 16., 34.), 10., 0x797979, 1.);
                    x += 16.
                }
            }
        }
        self.edit_field(
            g,
            Field::Filter,
            rect(path.right() + 10., y, search_w, 34.),
            "Search this folder",
            true,
        );
        let side = rect(
            b.x + 8.,
            b.y + 104.,
            (b.w * 0.19).clamp(138., 199.),
            b.h - 182.,
        );
        g.fill(side, 0x191919, 6., 1.);
        let mut y = self.begin_scroll(
            g,
            Scroll::Places,
            side.pad(5.),
            40. + self.browser.places.len() as f32 * 43.,
        );
        g.text(
            tr("Locations"),
            rect(side.x + 16., y, side.w - 26., 37.),
            13.,
            0x909090,
            Left,
        );
        y += 37.;
        for i in 0..self.browser.places.len() {
            let row = rect(side.x + 5., y, side.w - 10., 40.);
            y += 43.;
            let (name, dir) = &self.browser.places[i];
            let selected = dir == &self.browser.directory;
            let label = tr(name).to_owned();
            let k = self.react(A::Place(i), row, &label);
            if selected || k > 0. {
                g.fill(row, 0x252525, 5., if selected { 1. } else { k })
            }
            let icon = [0xe8b2, 0xe8d6, 0xe896, 0xe7f4, 0xe8a5, 0xe770]
                .get(i)
                .copied()
                .unwrap_or(0xeda2);
            g.glyph(
                icon,
                rect(row.x + 6., row.y, 32., row.h),
                16.,
                if selected { g.accent } else { 0x999999 },
                1.,
            );
            g.text(
                &label,
                rect(row.x + 45., row.y, row.w - 47., row.h),
                14.,
                0xbcbcbc,
                Left,
            );
        }
        self.end_scroll(g, Scroll::Places);
        let main = rect(
            side.right() + 14.,
            side.y,
            b.right() - side.right() - 28.,
            side.h,
        );
        let type_width = if main.w > 550. { 155. } else { 96. };
        let type_x = main.right() - type_width - 76.;
        g.text(
            tr("Name"),
            rect(main.x + 43., main.y, main.w - 230., 36.),
            13.,
            0x898989,
            Left,
        );
        g.text(
            tr("Type"),
            rect(type_x, main.y, type_width, 36.),
            13.,
            0x898989,
            Left,
        );
        g.text(
            tr("Size"),
            rect(main.right() - 78., main.y, 70., 36.),
            13.,
            0x898989,
            Center,
        );
        g.fill(rect(main.x, main.y + 37., main.w, 1.), 0x242424, 0., 1.);
        let list = rect(main.x, main.y + 40., main.w, main.h - 40.);
        let count = self.browser.visible.len();
        let top = self.begin_scroll(g, Scroll::Content, list, count as f32 * 40.);
        if count == 0 {
            let info = if self.browser.pending {
                tr("Loading…")
            } else if !self.browser.error.is_empty() {
                &self.browser.error
            } else {
                tr("This folder is empty.")
            };
            g.text(info, list, 14., 0x858585, Center);
        }
        for i in self.rows(Scroll::Content, 40., count) {
            let item = &self.browser.files[self.browser.visible[i]];
            let name = item.name.clone();
            let kind = item.kind;
            let size = item.size;
            let (icon, label) = match kind {
                FileType::Directory => (0xe8b7, "Folder"),
                FileType::Video => (0xe8b2, "Movie"),
                FileType::Sound => (0xe8d6, "Audio"),
                FileType::Subtitle => (0xe7f0, "Subtitles"),
                FileType::Playlist => (0xe90b, "Playlist"),
                _ => (0xe8a5, "File"),
            };
            let row = rect(list.x, top + i as f32 * 40., list.w - 9., 39.);
            let on = self.browser.selected.contains(&i);
            let k = self.react(A::File(i), row, &name);
            if on {
                g.fill(row, blend(g.theme(0x121212), g.accent, 0.16), 5., 1.)
            } else if k > 0. {
                g.fill(row, 0x232323, 5., k)
            }
            g.glyph(
                icon,
                rect(row.x + 6., row.y, 30., row.h),
                16.,
                if on { g.accent } else { 0x969696 },
                1.,
            );
            g.text(
                &name,
                rect(row.x + 43., row.y, type_x - row.x - 52., row.h),
                14.,
                if on { 0xffffff } else { 0xbcbcbc },
                Left,
            );
            g.text(
                tr(label),
                rect(type_x, row.y, type_width - 8., row.h),
                13.,
                0x929292,
                Left,
            );
            if kind != FileType::Directory {
                g.text(
                    &size_text(size),
                    rect(main.right() - 94., row.y, 75., row.h),
                    13.,
                    0x929292,
                    Center,
                )
            }
        }
        self.end_scroll(g, Scroll::Content);
        let y = b.bottom() - 54.;
        let w = if b.w < 780. { 103. } else { 161. };
        self.button(g, A::Back, rect(b.x + 20., y, 100., 34.), "Cancel", false);
        let accept = rect(b.right() - 139., y, 119., 34.);
        if purpose.folders() {
            g.text(
                &self.browser.directory.display().to_string(),
                rect(b.x + 135., y, b.w - 290., 34.),
                13.,
                0xbcbcbc,
                Left,
            );
        } else {
            let kind = rect(accept.x - w - if b.w < 780. { 10. } else { 37. }, y, w, 34.);
            let field = rect(b.x + 135., y, kind.x - b.x - 145., 34.);
            if self.browser.selected.len() > 1 {
                g.text(
                    &format!("{}{}", self.browser.selected.len(), tr(" items")),
                    field,
                    14.,
                    0xcacaca,
                    Left,
                );
            } else {
                self.edit_field(g, Field::Name, field, "File name", false)
            }
            let title = if self.browser.all {
                "All files"
            } else {
                match purpose {
                    Purpose::Subtitle => "Subtitles",
                    Purpose::Audio => "Audio",
                    Purpose::Playlist => "Playlist",
                    Purpose::SavePlaylist => "M3U8",
                    Purpose::SaveSnapshot => "PNG",
                    Purpose::ConvertDest => self.export_extension(),
                    _ => "Media",
                }
            };
            if purpose.saving() {
                g.text(title, kind, 14., 0x999999, Center)
            } else {
                self.drop_down(g, A::AllFiles, kind, tr(title))
            }
        }
        self.button(
            g,
            A::Accept,
            accept,
            if purpose.saving() {
                "Save"
            } else if purpose.folders() {
                "Choose folder"
            } else {
                "Open"
            },
            true,
        );
    }
}
