use super::*;
const NAV: [(Nav, &str, &str); 6] = [
    (Nav::Home, "Home", "home"),
    (Nav::Videos, "Videos", "library"),
    (Nav::Music, "Music", "audio"),
    (Nav::Streams, "Network", "stream"),
    (Nav::Lists, "Saved playlists", "lists"),
    (Nav::Recent, "Recent", "recent"),
];
// The shader needs the outgoing view as its background. Layout changes
// reuse the current list. Navigation transfers the old vectors here before
// loading the next directory, so no queue or thumbnail data is copied.
pub(super) struct PreviousLibrary {
    expanded: bool,
    grid: bool,
    nav: Nav,
    search: bool,
    busy: bool,
    row_height: f32,
    columns: usize,
    scroll: ScrollBar,
    rows: Option<(Vec<String>, Vec<usize>)>,
}
impl PreviousLibrary {
    pub(super) fn swap(&mut self, app: &mut App) {
        use std::mem::swap;
        let side = &mut app.side;
        swap(&mut self.expanded, &mut side.expanded);
        swap(&mut self.grid, &mut side.grid);
        swap(&mut self.nav, &mut side.nav);
        swap(&mut self.search, &mut side.search);
        swap(&mut self.busy, &mut side.busy);
        swap(&mut self.columns, &mut side.columns);
        swap(&mut self.row_height, &mut side.row_height);
        if let Some((files, visible)) = &mut self.rows {
            swap(files, &mut side.files);
            swap(visible, &mut side.visible);
        }
        swap(&mut self.scroll, app.scroll(Scroll::Side));
    }
}
impl App {
    pub(super) fn toggle_side(&mut self, open: bool) {
        if self.mini {
            return;
        }
        self.view_motion.direct(1.);
        if open && self.panel.panel != Panel::None {
            self.hide(true)
        }
        self.side.open = open;
        if open {
            self.load_nav()
        } else if self.field == Field::SideSearch {
            self.field = Field::None
        }
        self.side.motion.toward(
            if open { 1. } else { 0. },
            self.now,
            self.ms(if open { 418. } else { 280. }),
        );
        self.last_activity = self.now;
        self.dirty = true;
    }
    pub(super) fn side_transition(&mut self, origin: Rect, change: ViewChange) {
        self.previous_view = None;
        self.view_motion.direct(1.);
        if !self.motion()
            || self.panel.panel != Panel::None
            || self.mini
            || !self.side.open
            || !origin.valid()
        {
            return;
        }
        let entire = change == ViewChange::Expand;
        let side = &mut self.side;
        self.previous_view = Some(PreviousLibrary {
            expanded: side.expanded,
            grid: side.grid,
            nav: side.nav,
            search: side.search,
            busy: side.busy,
            row_height: side.row_height,
            columns: side.columns,
            scroll: self.scrolls[Scroll::Side as usize],
            rows: (change == ViewChange::Navigate).then(|| {
                (
                    std::mem::take(&mut side.files),
                    std::mem::take(&mut side.visible),
                )
            }),
        });
        self.view_origin = origin;
        self.view_dest = if entire {
            rect(0., 40., self.screen.w, self.screen.h - 40.)
        } else {
            self.library_bounds()
        };
        self.side.motion.direct(1.);
        self.view_motion
            .open(self.now, self.ms(if entire { 418. } else { 300. }));
    }
    pub(super) fn navigate(&mut self, nav: Nav, record: bool) {
        if self.side.nav != nav {
            self.side_transition(self.find(A::SideNav(nav)), ViewChange::Navigate);
            if record {
                self.side.history.truncate(self.side.point + 1);
                self.side.history.push(nav);
                self.side.point += 1;
            }
        }
        self.side.nav = nav;
        self.side.search = false;
        self.field = Field::None;
        self.edit(Field::SideSearch).assign("", false);
        self.scroll(Scroll::Side).pos = 0.;
        self.load_nav()
    }
    pub(super) fn filter_side(&mut self) {
        let query = self.value(Field::SideSearch).trim().to_lowercase();
        self.side.visible.clear();
        self.side.visible.extend(
            self.side
                .files
                .iter()
                .enumerate()
                .filter(|(_, path)| {
                    query.is_empty() || display_name(path).to_lowercase().contains(&query)
                })
                .map(|(i, _)| i),
        );
        if self.side.desc {
            self.side.visible.reverse()
        }
        self.side.cursor = 0;
        self.dirty = true;
    }
    pub(super) fn load_nav(&mut self) {
        self.side.files.clear();
        self.side.busy = false;
        self.side.reader.cancel();
        match self.side.nav {
            Nav::Home => {
                let favorites: std::collections::HashSet<_> = self.prefs.favorites.iter().collect();
                self.side.files.clone_from(&self.prefs.favorites);
                self.side.files.extend(
                    self.queue
                        .items
                        .iter()
                        .filter(|i| !favorites.contains(&i.path))
                        .map(|i| i.path.clone()),
                )
            }
            Nav::Videos | Nav::Music | Nav::Lists => {
                let lists = self.side.nav == Nav::Lists;
                let dir = if lists {
                    self.prefs.dir.join("Playlists")
                } else {
                    self.root(self.side.nav == Nav::Music)
                };
                self.side.directory = dir.clone();
                if !lists || dir.is_dir() {
                    self.side.busy = true;
                    self.side.reader.request(Listing {
                        dir,
                        recursive: !lists && self.prefs.on(P::SubFolders),
                        media_only: !lists,
                        purpose: if lists {
                            Purpose::Playlist
                        } else {
                            Purpose::Media
                        },
                        ..Listing::default()
                    })
                }
            }
            Nav::Streams => self.side.files.clone_from(&self.side.streams),
            Nav::Recent => self.side.files.clone_from(&self.prefs.recent),
        }
        self.filter_side()
    }
    pub(super) fn library_bounds(&self) -> Rect {
        if self.side.expanded {
            return rect(0., 40., self.screen.w, self.screen.h - 40.);
        }
        let width = 427f32.min(self.screen.w - 10.);
        rect(
            if self.prefs.on(P::SideRight) {
                self.screen.w - width
            } else {
                0.
            },
            40.,
            width,
            self.screen.h - 94.,
        )
    }
    pub(super) fn sliding_library(&self, dpi: f32) -> Rect {
        let b = self.library_bounds();
        let hidden = 1. - smooth(self.side.motion.at(self.now));
        // Include the shadow and keep text aligned to physical pixels.
        let dx = ((b.w + 18.) * hidden * dpi).round() / dpi;
        b.offset(if self.prefs.on(P::SideRight) { dx } else { -dx }, 0.)
    }
    pub(super) fn library(&mut self, g: &G, b: Rect) {
        let full = self.side.expanded;
        self.hit(A::Block, b, "");
        if !full {
            g.shadow(b, 2., 1.)
        }
        g.fill(b, 0x0e0e0e, 0., 1.);
        let wide = full && b.w >= 880.;
        let nav = if wide {
            rect(b.x + 5., b.y + 7., 190., b.h - 14.)
        } else {
            rect(b.x, b.y, 50., b.h)
        };
        g.fill(nav, 0x191919, if wide { 7. } else { 0. }, 1.);
        let step = 46f32.min((nav.h - 14.) / 7.);
        let selected = self.side.nav;
        let items = NAV
            .into_iter()
            .map(|(n, text, icon)| (A::SideNav(n), text, icon, n == selected))
            .chain([(A::Browse(Purpose::Enqueue), "Add", "add", false)]);
        for (i, (action, label, icon, on)) in items.enumerate() {
            let row = rect(nav.x, nav.y + 6. + step * i as f32, nav.w, step);
            let k = self.react(action, row, label);
            if k > 0. {
                g.fill(row.pad(3.), 0x292929, 5., k)
            }
            let slot = rect(row.x, row.y, 50., row.h);
            let c = if on {
                g.accent
            } else {
                blend(0x909090, 0xe0e0e0, k)
            };
            if i == 2 {
                g.glyph(0xe8d6, slot, 18., c, 1.)
            } else {
                g.icon(icon, slot, 1., 1., c)
            }
            if wide {
                g.text(
                    tr(label),
                    rect(row.x + 50., row.y, row.w - 56., row.h),
                    14.,
                    if on { 0xe7e7e7 } else { 0xb4b4b4 },
                    Left,
                )
            }
        }
        let left = nav.right() + if wide { 25. } else { 20. };
        let right = b.right() - 20.;
        let top = rect(left, b.y + 15., right - left, 34.);
        let previous = if self.side.point > 0 {
            A::SideHistory(-1)
        } else {
            A::None
        };
        let next = if self.side.point + 1 < self.side.history.len() {
            A::SideHistory(1)
        } else {
            A::None
        };
        self.glyph(
            g,
            previous,
            rect(left - 6., top.y, 34., 34.),
            0xe72b,
            "Back",
            false,
        );
        self.glyph(
            g,
            next,
            rect(left + 28., top.y, 34., 34.),
            0xe72a,
            "Forward",
            false,
        );
        let title = tr(NAV[self.side.nav as usize].1);
        g.text(
            title,
            rect(
                left + 69.,
                top.y,
                if wide {
                    (top.w - 565.).max(95.)
                } else {
                    top.w - 151.
                },
                34.,
            ),
            16.,
            0xc9c9c9,
            Left,
        );
        self.icon(
            g,
            A::SideMore(usize::MAX),
            rect(right - 66., top.y, 34., 34.),
            "menu",
            "More",
            false,
        );
        self.glyph(
            g,
            A::SideExpand,
            rect(right - 29., top.y, 34., 34.),
            if full { 0xe73f } else { 0xe8a7 },
            if full { "Collapse" } else { "Expand" },
            false,
        );
        let y = if wide { top.y } else { top.y + 44. };
        let search = wide || self.side.search;
        let width = if wide {
            (top.w * 0.25).clamp(115., 259.)
        } else if search {
            top.w - 123.
        } else {
            34.
        };
        let search_box = rect(right - width - if wide { 76. } else { 0. }, y, width, 34.);
        if search {
            self.edit_field(g, Field::SideSearch, search_box, "Search", true)
        } else {
            self.glyph(g, A::SideSearch, search_box, 0xe721, "Search", false)
        }
        self.glyph(
            g,
            A::SideView,
            rect(search_box.x - 40., y, 34., 34.),
            if self.side.grid { 0xe8fd } else { 0xf0e2 },
            "Change view",
            false,
        );
        self.glyph(
            g,
            A::SideSort,
            rect(search_box.x - 76., y, 34., 34.),
            0xe8cb,
            "Sort by name",
            self.side.desc,
        );
        let n = self.side.visible.len();
        if wide || !self.side.search {
            let count = format!("{n}{}", tr(if n == 1 { " item" } else { " items" }));
            let x = if wide { search_box.x - 174. } else { left };
            g.text(
                &count,
                rect(x, y, 89., 34.),
                14.,
                0x969696,
                if wide { Right } else { Left },
            );
        }
        g.fill(rect(left, y + 45., top.w, 1.), 0x222222, 0., 1.);
        let content = rect(left, y + 55., top.w + 12., b.bottom() - y - 60.);
        self.library_files(g, content);
        if full && self.active() {
            self.mini_card(g, b)
        }
    }
    fn library_files(&mut self, g: &G, list: Rect) {
        let grid = self.side.grid;
        let n = self.side.visible.len();
        let columns = if grid {
            ((list.w + 10.) / 310.).floor().max(1.) as usize
        } else {
            1
        };
        let w = if grid {
            (list.w - 12. - (columns - 1) as f32 * 22.) / columns as f32
        } else {
            list.w - 12.
        };
        let h = if grid { w * 0.5625 + 58. } else { 43. };
        // Keep the first visible file in view when changing layout or DPI.
        let old_h = self.side.row_height;
        let old_columns = self.side.columns;
        if old_h > 0. && (old_columns != columns || (old_h - h).abs() > 0.01) {
            let scroll = self.scroll(Scroll::Side);
            let row = scroll.pos / old_h;
            let index = row.floor() as usize * old_columns;
            scroll.pos = ((index / columns) as f32 + row.fract()) * h;
        }
        self.side.columns = columns;
        self.side.row_height = h;
        let rows = n.div_ceil(columns);
        let first = self.begin_scroll(g, Scroll::Side, list, rows as f32 * h + 9.);
        if n == 0 {
            let label = if self.side.busy {
                "Loading…"
            } else if self.side.nav == Nav::Recent && !self.prefs.on(P::Recent) {
                "History is disabled."
            } else {
                "No media found."
            };
            g.text(
                tr(label),
                list.center(list.w, 36.).offset(0., -23.),
                14.,
                0x999999,
                Center,
            );
            if !self.side.busy {
                self.button(
                    g,
                    A::SideAdd,
                    list.center(201., 34.).offset(0., 22.),
                    match self.side.nav {
                        Nav::Lists => "Create playlist",
                        Nav::Streams => "Open stream…",
                        Nav::Videos | Nav::Music => "Choose library folder",
                        Nav::Recent => "Preferences",
                        Nav::Home => "Open file",
                    },
                    true,
                )
            }
        }
        for row in self.rows(Scroll::Side, h, rows) {
            for column in 0..columns {
                let Some(&i) = self.side.visible.get(row * columns + column) else {
                    break;
                };
                let path = self.side.files[i].clone();
                let name = display_name(&path);
                let on = self.queue.current().is_some_and(|x| x.path == path);
                let b = rect(
                    list.x + column as f32 * (w + 22.),
                    first + row as f32 * h + if grid { 7. } else { 0. },
                    w,
                    h - if grid { 7. } else { 0. },
                );
                let k = self.react(A::SideItem(i), b, &name);
                let picture = rect(
                    b.x,
                    b.y + if grid { 0. } else { 5. },
                    if grid { w } else { 32. },
                    if grid { w * 0.5625 } else { 32. },
                );
                let kind = files::kind(&path);
                let image = if self.prefs.on(P::Thumbnails) && kind == FileType::Video {
                    self.thumbnail(&path, true).and_then(|p| p.bitmap.clone())
                } else {
                    None
                };
                if let Some(img) = image {
                    let size = unsafe { img.GetPixelSize() };
                    let scale = (picture.w / size.width as f32).max(picture.h / size.height as f32);
                    g.clip(picture);
                    g.image(
                        &img,
                        picture.center(size.width as f32 * scale, size.height as f32 * scale),
                        1.,
                    );
                    g.unclip();
                } else {
                    g.fill(picture, 0x191919, 4., 1.);
                    g.glyph(
                        match kind {
                            FileType::Sound => 0xe8d6,
                            FileType::Playlist => 0xe90b,
                            _ => 0xe8b2,
                        },
                        picture,
                        if grid { 38. } else { 14. },
                        0x909090,
                        1.,
                    );
                }
                if on && self.state.length > 0 {
                    g.fill(
                        rect(
                            picture.x,
                            picture.bottom() - 2.,
                            picture.w * self.display_time as f32 / self.state.length as f32,
                            2.,
                        ),
                        g.accent,
                        0.,
                        1.,
                    );
                }
                if k > 0. || on && !grid {
                    g.raw(picture, 0, 4., 0.3);
                    g.glyph(
                        if on && self.playing() { 0xe769 } else { 0xe768 },
                        picture,
                        if grid { 24. } else { 16. },
                        if on { g.accent } else { 0xeeeeee },
                        1.,
                    );
                }
                let text = if grid {
                    rect(b.x, picture.bottom() + 4., b.w - 28., 34.)
                } else {
                    rect(b.x + 42., b.y, b.w - 78., b.h)
                };
                g.text(
                    &name,
                    text,
                    14.,
                    if on {
                        g.accent
                    } else {
                        blend(0xafafaf, 0xffffff, k)
                    },
                    Left,
                );
                if b.inside(self.mouse.0, self.mouse.1) {
                    self.icon(
                        g,
                        A::SideMore(i),
                        rect(b.right() - 29., text.cy() - 14., 28., 28.),
                        "menu",
                        "More",
                        false,
                    )
                }
            }
        }
        self.end_scroll(g, Scroll::Side);
    }
    fn mini_card(&mut self, g: &G, b: Rect) {
        let w = (b.w * 0.4).min(392.);
        let h = (w - 18.) * 0.5625 + 114.;
        let card = rect(b.right() - 14. - w, b.bottom() - 14. - h, w, h);
        self.hit(A::Block, card, "");
        g.shadow(card, 10., 1.);
        g.fill(card, 0x1d1d1d, 10., 1.);
        g.stroke(card, 0x353535, 10., 1.);
        let video = rect(card.x + 9., card.y + 9., w - 18., h - 114.);
        self.hit(A::SideExpand, video, "");
        self.movie(g, video, true);
        if video.inside(self.mouse.0, self.mouse.1) {
            self.mini_controls(g, video, false)
        }
        let rail = rect(video.x, video.bottom() + 5., video.w, 13.);
        self.hit(A::MiniSeek, rail, "");
        g.fill(rail, 0x090909, 4., 1.);
        if self.state.length > 0 {
            g.fill(
                rect(
                    rail.x + 2.,
                    rail.y + 2.,
                    (rail.w - 4.) * self.display_time as f32 / self.state.length as f32,
                    9.,
                ),
                g.accent,
                3.,
                0.7,
            )
        }
        g.text(
            &self.title(),
            rect(card.x + 15., rail.bottom() + 4., w - 30., 32.),
            14.,
            0xcacaca,
            Left,
        );
        let time = format!(
            "{}   /   {}",
            timestamp(self.display_time, false),
            timestamp(self.state.length, false)
        );
        g.text(
            &time,
            rect(card.x + 15., rail.bottom() + 33., w - 70., 28.),
            13.,
            0x929292,
            Left,
        );
        self.icon(
            g,
            A::Show(Panel::Queue, 0),
            rect(card.right() - 46., card.bottom() - 44., 34., 32.),
            "playlist",
            "Queue",
            false,
        );
    }
}
