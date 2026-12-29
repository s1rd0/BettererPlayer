use super::*;
use std::time::Duration;
fn build() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("build")
}
fn sample() -> String {
    build()
        .join("samples/A Lake at Sunset.mp4")
        .display()
        .to_string()
}
fn make(warp: bool) -> Result<(App, G)> {
    let dir = build().join("rust-tests");
    std::fs::create_dir_all(dir.join("ui"))?;
    let media = build().join("samples");
    let mut prefs = Settings::default();
    prefs.dir = dir.join("profile");
    let places = [
        "Videos",
        "Music",
        "Downloads",
        "Desktop",
        "Documents",
        "This PC",
    ]
    .into_iter()
    .map(|n| {
        (
            n.to_owned(),
            if n == "This PC" {
                PathBuf::new()
            } else if n == "Videos" {
                media.clone()
            } else {
                dir.join(n)
            },
        )
    })
    .collect();
    let location = Location {
        videos: media.clone(),
        music: dir.join("Music"),
        pictures: dir,
        places,
    };
    let engine = Engine::new(
        Some(&Path::new(env!("CARGO_MANIFEST_DIR")).join("dist/runtime")),
        true,
        0,
    )?;
    let mut app = App::new(prefs, location, engine, true);
    app.prefs.set(P::Language, 1);
    settings::language(1);
    app.prefs.set(P::Welcome, 1);
    app.system_motion = false;
    let mut g = G::new(None, warp)?;
    g.resize(1280, 720, 1.)?;
    Ok((app, g))
}
fn snap(app: &mut App, g: &mut G, label: &str) -> Result<()> {
    app.render(g)?;
    let data = g.read()?;
    assert!(data.windows(2).any(|p| p[0] != p[1]), "blank {label}");
    for hit in &app.hits {
        assert!(
            hit.b.valid()
                && hit.b.x >= 0.
                && hit.b.y >= 0.
                && hit.b.right() <= app.screen.w + 0.01
                && hit.b.bottom() <= app.screen.h + 0.01,
            "{label}: {:?} {:?}",
            hit.key,
            hit.b
        );
    }
    g.screenshot(&build().join("rust-tests/ui").join(format!("{label}.png")))?;
    Ok(())
}
fn until(app: &mut App, g: &mut G, predicate: impl Fn(&App, &G) -> bool) -> Result<()> {
    let start = Instant::now();
    loop {
        app.clock();
        app.update(g)?;
        if predicate(app, g) {
            return Ok(());
        }
        anyhow::ensure!(
            start.elapsed() < Duration::from_secs(8),
            "timeout waiting for player: {:?}",
            app.state
        );
        std::thread::sleep(Duration::from_millis(6));
    }
}
#[test]
#[ignore = "requires generated media and runtime"]
fn native_views() -> Result<()> {
    let _com = engine::Apartment::new();
    let (mut app, mut g) = make(std::env::var_os("BP_WARP").is_some())?;
    snap(&mut app, &mut g, "player")?;
    app.show(Panel::Prefs, 0, Rect::default());
    app.render(&mut g)?;
    click(&mut app, &mut g, A::Value(P::TextIcon, 1), false)?;
    assert!(app.prefs.on(P::TextIcon) && g.text_icon);
    app.setting(P::Language, 2);
    snap(&mut app, &mut g, "icon-choice")?;
    app.setting(P::Language, 1);
    app.hide(true);
    snap(&mut app, &mut g, "wordmark")?;
    let theme = app.prefs[P::Theme];
    app.prefs.set(P::Theme, 1);
    g.resize(1100, 650, 1.25)?;
    snap(&mut app, &mut g, "player-light")?;
    app.show(Panel::Prefs, 0, Rect::default());
    app.render(&mut g)?;
    click(&mut app, &mut g, A::Value(P::TextIcon, 0), false)?;
    assert!(!app.prefs.on(P::TextIcon) && !g.text_icon);
    snap(&mut app, &mut g, "light-preferences")?;
    app.hide(true);
    app.prefs.set(P::Theme, theme);
    g.resize(1280, 720, 1.)?;
    // Use a neutral example folder in welcome screenshots on every host.
    app.prefs.directories.push(r"C:\Videos".into());
    for (p, t, name) in [
        (Panel::Menu, 0, "menu"),
        (Panel::Prefs, 0, "preferences"),
        (Panel::Prefs, 2, "glass"),
        (Panel::Tracks(Kind::Sub), 0, "tracks"),
        (Panel::Quick, 0, "quick"),
        (Panel::Help, 0, "help"),
        (Panel::About, 0, "about"),
        (Panel::Onboard, 0, "welcome"),
        (Panel::Onboard, 1, "welcome2"),
    ] {
        app.show(p, t, Rect::default());
        app.system_motion = true;
        snap(&mut app, &mut g, name)?;
        app.system_motion = false;
    }
    app.prefs.directories.clear();
    app.hide(true);
    app.browse(Purpose::Media, Rect::default());
    until(&mut app, &mut g, |a, _| !a.browser.pending)?;
    assert_eq!(app.browser.visible.len(), 5);
    snap(&mut app, &mut g, "files")?;
    app.hide(true);
    let list = Listing {
        dir: build().join("samples"),
        media_only: true,
        ..Listing::default()
    }
    .read(&|| false);
    app.enqueue(
        list.files.into_iter().map(|r| r.path).collect(),
        false,
        true,
    );
    until(&mut app, &mut g, |a, g| {
        g.frame.is_some() && a.state.position > 1250 && a.state.tracks(Kind::Sub).len() >= 3
    })?;
    app.pause(true);
    until(&mut app, &mut g, |a, _| a.state.status == Status::Paused)?;
    snap(&mut app, &mut g, "movie")?;
    app.show(Panel::Tracks(Kind::Sub), 0, Rect::default());
    snap(&mut app, &mut g, "subtitles")?;
    app.show(Panel::Queue, 0, Rect::default());
    snap(&mut app, &mut g, "queue")?;
    app.hide(true);
    app.toggle_side(true);
    app.side.grid = true;
    app.side.expanded = true;
    app.render(&mut g)?;
    until(&mut app, &mut g, |a, _| {
        a.cache.values().filter(|t| t.bitmap.is_some()).count() == 5
    })?;
    snap(&mut app, &mut g, "gallery")?;
    app.toggle_side(false);
    app.side.expanded = false;
    app.setting(P::Language, 2);
    g.resize(640, 420, 1.)?;
    for p in [
        Panel::Menu,
        Panel::Quick,
        Panel::Prefs,
        Panel::Queue,
        Panel::Tracks(Kind::Video),
        Panel::Tracks(Kind::Audio),
        Panel::Tracks(Kind::Sub),
        Panel::Browse,
        Panel::Network,
        Panel::Help,
        Panel::About,
        Panel::Convert,
        Panel::Jump,
        Panel::Disc,
        Panel::Match,
        Panel::Onboard,
        Panel::Playlist,
        Panel::Info,
        Panel::Capture,
    ] {
        app.show(p, 0, Rect::default());
        app.render(&mut g)?;
        assert_eq!(app.panel.bounds.intersect(app.screen), app.panel.bounds);
    }
    app.show(Panel::Prefs, 0, Rect::default());
    snap(&mut app, &mut g, "small")?;
    click(&mut app, &mut g, A::Value(P::TextIcon, 1), false)?;
    assert!(g.text_icon);
    app.setting(P::Language, 1);
    Ok(())
}

// Resolve the same hit regions exposed to the window procedure. This catches
// clipped targets and overlapping actions which a direct action call misses.
fn click(app: &mut App, g: &mut G, key: A, double: bool) -> Result<()> {
    let b = app.find(key);
    assert!(
        b.valid(),
        "missing target {key:?} in {:?} at tab {}",
        app.panel.panel,
        app.panel.tab
    );
    assert_eq!(app.hit_at(b.cx(), b.cy()).key, key, "overlapping target");
    app.pointer(g, b.cx(), b.cy());
    app.mouse_down(g, b.cx(), b.cy(), Modifiers::default(), double);
    app.mouse_up(g, b.cx(), b.cy());
    app.render(g)
}
#[test]
#[ignore = "requires generated media and runtime"]
fn independent_track_menus_and_about() -> Result<()> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
    let _com = engine::Apartment::new();
    let (mut app, mut g) = make(std::env::var_os("BP_WARP").is_some())?;
    app.setting(P::Language, 2);
    for (width, height, dpi) in [(640, 420, 1.), (1280, 720, 1.), (1600, 900, 1.25)] {
        app.resize(&mut g, width, height, dpi)?;
        app.render(&mut g)?;
        let mut last = app.find(A::Mute).right();
        for (kind, page, label) in [
            (Kind::Video, Page::Video, "video"),
            (Kind::Audio, Page::Sound, "audio"),
            (Kind::Sub, Page::Subs, "subtitles"),
        ] {
            let item = A::Show(Panel::Tracks(kind), 0);
            let area = app.find(item);
            assert!(area.x > last && area.right() < app.find(A::Show(Panel::Quick, 0)).x);
            last = area.right();
            click(&mut app, &mut g, item, false)?;
            assert_eq!(app.panel.panel, Panel::Tracks(kind));
            assert_eq!(app.panel.anchor, area);
            assert!(!app.hits.iter().any(|h| matches!(h.key, A::Tab(_))));
            assert!(app.find(A::Prefs(page)).valid());
            assert!(app.find(A::Back).valid());
            assert_eq!(app.find(A::Choose(P::Fit)).valid(), kind == Kind::Video);
            if kind == Kind::Video {
                assert_eq!(app.find(A::Choose(P::Fit)).h, 34.);
            }
            assert_eq!(app.find(A::RefreshDevices).valid(), kind == Kind::Audio);
            assert_eq!(app.find(A::StartMatch).valid(), kind == Kind::Sub);
            if dpi == 1. {
                snap(&mut app, &mut g, &format!("pl-{label}-{width}"))?;
            }
            if kind == Kind::Video {
                click(&mut app, &mut g, A::Choose(P::Fit), false)?;
                assert!(!app.choice.options.is_empty());
            }
        }
        click(
            &mut app,
            &mut g,
            A::Show(Panel::Tracks(Kind::Sub), 0),
            false,
        )?;
        assert_eq!(app.panel.panel, Panel::None);
        for (kind, page) in [
            (Kind::Video, Page::Video),
            (Kind::Audio, Page::Sound),
            (Kind::Sub, Page::Subs),
        ] {
            click(&mut app, &mut g, A::Show(Panel::Tracks(kind), 0), false)?;
            click(&mut app, &mut g, A::Prefs(page), false)?;
            assert_eq!(app.page, page);
            app.hide(true);
            app.render(&mut g)?;
        }
        click(&mut app, &mut g, A::Show(Panel::About, 0), false)?;
        assert!(!app.find(A::Back).valid());
        assert_eq!(app.hits.iter().filter(|h| h.key == A::Close).count(), 1);
        if dpi == 1. {
            snap(&mut app, &mut g, &format!("pl-about-{width}"))?;
        }
        click(&mut app, &mut g, A::Close, false)?;
        assert_eq!(app.panel.panel, Panel::None);
        click(&mut app, &mut g, A::Show(Panel::About, 0), false)?;
        app.key(&g, VK_ESCAPE, Modifiers::default(), false, 0);
        assert_eq!(app.panel.panel, Panel::None);
    }
    settings::language(1);
    Ok(())
}

#[test]
#[ignore = "requires generated media and runtime"]
fn sidebar_and_queue_slides() -> Result<()> {
    let _com = engine::Apartment::new();
    let (mut app, mut g) = make(std::env::var_os("BP_WARP").is_some())?;
    app.setting(P::Language, 2);
    app.system_motion = true;
    app.prefs.set(P::Hints, 0);
    app.prefs.set(P::Thumbnails, 0);
    app.render(&mut g)?;
    for right in [false, true] {
        app.prefs.set(P::SideRight, i32::from(right));
        click(&mut app, &mut g, A::Sidebar, false)?;
        app.leave();
        app.render(&mut g)?;
        let first = g.read()?;
        let target = app.library_bounds();
        let initial = app.sliding_library(g.dpi);
        assert!(if right {
            initial.x >= app.screen.w
        } else {
            initial.right() <= 0.
        });
        app.now += 209.;
        snap(
            &mut app,
            &mut g,
            if right { "slide-right" } else { "slide-left" },
        )?;
        let mid = app.sliding_library(g.dpi);
        assert_eq!((mid.y, mid.h, mid.w), (target.y, target.h, target.w));
        let part = mid.intersect(app.screen);
        assert!((190. ..220.).contains(&part.w));
        assert_ne!(app.hit_at(part.cx(), part.cy()).key, A::Video);
        assert_eq!(app.hit_at(target.cx(), target.cy()).key, A::Video);
        let frame = g.read()?;
        assert!(first[..40 * 1280 * 4] == frame[..40 * 1280 * 4]);
        assert!(first[666 * 1280 * 4..] == frame[666 * 1280 * 4..]);
        // The entire height arrives together, not just the top of the panel.
        for y in [67usize, 355, 635] {
            let i = (y * 1280 + part.cx() as usize) * 4;
            assert_ne!(first[i..i + 3], frame[i..i + 3]);
        }
        click(&mut app, &mut g, A::Sidebar, false)?;
        assert_eq!(app.sliding_library(g.dpi), mid);
        app.now += 75.;
        app.render(&mut g)?;
        assert!(app.sliding_library(g.dpi).intersect(app.screen).w < part.w);
        app.now += 300.;
        app.update(&mut g)?;
        app.render(&mut g)?;
        assert!(!app.side.open && !app.side.motion.running(app.now));
    }

    large_queue(&mut app);
    app.render(&mut g)?;
    app.scroll(Scroll::Content).set(46. * 125.);
    app.render(&mut g)?;
    let bounds = app.panel.bounds;
    assert!(app.find(A::QueueItem(125)).valid());
    click(&mut app, &mut g, A::Tab(1), false)?;
    app.now += 130.;
    snap(&mut app, &mut g, "queue-slide")?;
    assert_eq!(app.panel.bounds, bounds);
    assert!((app.queue_position() - 0.5).abs() < 0.001);
    assert!(!app.find(A::QueueItem(125)).valid());
    assert!(app.find(A::Edit(Field::MarkName)).x > bounds.cx());
    let position = app.queue_position();
    click(&mut app, &mut g, A::Tab(0), false)?;
    assert_eq!(app.queue_position(), position);
    app.now += 300.;
    app.render(&mut g)?;
    assert_eq!(app.queue_position(), 0.);
    assert!(app.find(A::QueueItem(125)).valid());
    assert_eq!(app.scroll(Scroll::Content).pos, 125. * 46.);
    for tab in [2, 1, 0] {
        click(&mut app, &mut g, A::Tab(tab), false)?;
        app.now += 460.;
        app.render(&mut g)?;
        assert_eq!(app.queue_position(), tab as f32);
        assert_eq!(app.panel.bounds, bounds);
    }
    app.system_motion = false;
    click(&mut app, &mut g, A::Tab(1), false)?;
    assert_eq!(app.queue_position(), 1.);
    assert!(!app.tab_motion.running(app.now));
    settings::language(1);
    Ok(())
}

#[test]
#[ignore = "requires generated media and runtime"]
fn pointer_and_keyboard() -> Result<()> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    let _com = engine::Apartment::new();
    let (mut app, mut g) = make(false)?;
    app.render(&mut g)?;
    click(&mut app, &mut g, A::Show(Panel::About, 0), false)?;
    assert_eq!(app.panel.panel, Panel::About);
    app.key(&g, VK_ESCAPE, Modifiers::default(), false, 0);
    app.render(&mut g)?;
    assert_eq!(app.panel.panel, Panel::None);
    let menu = A::Show(Panel::Menu, 0);
    click(&mut app, &mut g, menu, false)?;
    click(&mut app, &mut g, A::Browse(Purpose::Media), false)?;
    until(&mut app, &mut g, |a, _| !a.browser.pending)?;
    app.render(&mut g)?;
    assert_eq!(app.browser.visible.len(), 5);
    let ctrl = Modifiers {
        ctrl: true,
        ..Default::default()
    };
    app.key(&g, VK_F, ctrl, false, 0);
    app.key(&g, VK_L, Modifiers { alt: true, ..ctrl }, false, 0);
    app.character('ł');
    assert_eq!(app.value(Field::Filter), "ł");
    assert_eq!(app.field, Field::Filter);
    app.key(&g, VK_A, ctrl, false, 0);
    for c in "lake".chars() {
        app.character(c);
    }
    assert_eq!(app.browser.visible.len(), 1);
    app.render(&mut g)?;
    click(&mut app, &mut g, A::File(0), false)?;
    assert_eq!(app.browser.selected.len(), 1);
    click(&mut app, &mut g, A::File(0), true)?;
    until(&mut app, &mut g, |a, g| {
        g.frame.is_some() && a.state.seekable && a.state.tracks(Kind::Sub).len() >= 3
    })?;
    assert_eq!(
        Path::new(&app.queue.current().unwrap().path),
        Path::new(&sample())
    );
    assert_eq!(app.panel.panel, Panel::None);
    app.pause(true);
    until(&mut app, &mut g, |a, _| a.state.status == Status::Paused)?;
    app.render(&mut g)?;
    let subtitle = A::Show(Panel::Tracks(Kind::Sub), 0);
    let audio = A::Show(Panel::Tracks(Kind::Audio), 0);
    click(&mut app, &mut g, subtitle, false)?;
    let id = app
        .state
        .tracks(Kind::Sub)
        .iter()
        .find(|t| t.name.ends_with(".pl.srt"))
        .unwrap()
        .id;
    click(&mut app, &mut g, A::SetTrack(Kind::Sub, id), false)?;
    until(&mut app, &mut g, |a, _| a.state.selected(Kind::Sub) == id)?;
    assert_eq!(app.state.status, Status::Paused);
    click(&mut app, &mut g, audio, false)?;
    assert_eq!(app.panel.panel, Panel::Tracks(Kind::Audio));
    click(
        &mut app,
        &mut g,
        A::Show(Panel::Tracks(Kind::Video), 0),
        false,
    )?;
    assert_eq!(app.panel.panel, Panel::Tracks(Kind::Video));
    assert!(app.find(A::Choose(P::Fit)).valid());
    click(&mut app, &mut g, subtitle, false)?;
    assert_eq!(app.panel.panel, Panel::Tracks(Kind::Sub));
    click(&mut app, &mut g, subtitle, false)?;
    assert_eq!(app.panel.panel, Panel::None);
    click(&mut app, &mut g, menu, false)?;
    let (x, y) = (app.screen.cx(), app.screen.cy());
    assert_eq!(app.hit_at(x, y).key, A::Video);
    app.mouse_down(&g, x, y, Modifiers::default(), false);
    app.mouse_up(&g, x, y);
    assert_eq!(app.panel.panel, Panel::None);
    assert_eq!(app.click_deadline, 0.);
    app.key(&g, VK_P, ctrl, false, 0);
    app.render(&mut g)?;
    assert_eq!(app.panel.panel, Panel::Prefs);
    click(&mut app, &mut g, A::Prefs(Page::Glass), false)?;
    assert_eq!(app.page, Page::Glass);
    app.system_motion = true;
    app.prefs.set(P::Motion, 2);
    click(&mut app, &mut g, A::TestGlass, false)?;
    let first = g.read()?;
    app.now += 210.;
    app.render(&mut g)?;
    let intermediate = g.read()?;
    assert!(first != intermediate);
    app.now += 1000.;
    app.render(&mut g)?;
    assert!(!app.test_motion.running(app.now));
    assert!(g.read()? != intermediate);
    app.hide(true);
    app.render(&mut g)?;
    for _ in 0..3 {
        click(&mut app, &mut g, subtitle, false)?;
        app.now += 90.;
        app.render(&mut g)?;
        assert_eq!(app.panel.panel, Panel::Tracks(Kind::Sub));
        click(&mut app, &mut g, audio, false)?;
        assert_eq!(app.panel.panel, Panel::Tracks(Kind::Audio));
        click(&mut app, &mut g, audio, false)?;
        assert!(app.panel.closing);
        app.now += 36.;
        app.render(&mut g)?;
    }
    app.now += 500.;
    app.update(&mut g)?;
    assert_eq!(app.panel.panel, Panel::None);
    assert_eq!(app.page, Page::Glass);
    Ok(())
}
fn large_queue(app: &mut App) {
    app.queue.clear();
    let dir = build().join("samples");
    app.queue
        .add((0..10000).map(|i| dir.join(format!("Video {i}.mp4")).display().to_string()));
    app.queue.index = Some(0);
    for item in app.queue.items.iter().take(40) {
        app.cache.entry(item.path.clone()).or_default().asked = true;
    }
    app.show(Panel::Queue, 0, Rect::default());
    app.panel.motion.direct(1.);
}
#[test]
#[ignore = "requires generated media and runtime"]
fn reorder_and_scroll_large_queue() -> Result<()> {
    let _com = engine::Apartment::new();
    let (mut app, mut g) = make(false)?;
    large_queue(&mut app);
    let id = app.queue.current().unwrap().id;
    app.render(&mut g)?;
    assert_eq!(app.queue.items.len(), 10000);
    assert!(app.hits.len() < 150);
    let from = app.find(A::Drag(0));
    let to = app.find(A::Drag(3));
    assert!(from.valid() && to.valid());
    app.mouse_down(&g, from.cx(), from.cy(), Modifiers::default(), false);
    app.pointer(&g, to.cx(), to.cy());
    app.mouse_up(&g, to.cx(), to.cy());
    assert_eq!(app.queue.index, Some(3));
    assert_eq!(app.queue.current().unwrap().id, id);
    app.wheel(-9999., to.cx(), to.cy(), Modifiers::default());
    app.render(&mut g)?;
    assert!(app.find(A::QueueItem(9999)).valid());
    assert!(!app.find(A::QueueItem(0)).valid());
    assert!(app.hits.len() < 150);
    Ok(())
}

fn render_batch(app: &mut App, g: &mut G, transition: bool) -> Result<f64> {
    let start = app.now;
    let mut timer = Instant::now();
    for i in 0..128 {
        if i == 8 {
            g.finish_batch()?;
            timer = Instant::now();
        }
        if transition {
            app.now = start + (f64::from(i % 24) + 0.5) * 400. / 24.;
        } else {
            app.now += 1000. / 60.;
        }
        app.render(g)?;
    }
    g.finish_batch()?;
    Ok(timer.elapsed().as_secs_f64() * 1000. / 120.)
}

#[test]
#[ignore = "offscreen benchmark with generated media and runtime"]
fn benchmark() -> Result<()> {
    let _com = engine::Apartment::new();
    let t0 = Instant::now();
    let (mut app, mut g) = make(false)?;
    app.prefs.set(P::Osd, 0);
    app.prefs.set(P::Hints, 0);
    app.system_motion = true;
    let init = t0.elapsed().as_secs_f64() * 1000.;
    app.render(&mut g)?;
    g.finish_batch()?;
    let first_view = t0.elapsed().as_secs_f64() * 1000.;
    let start = Instant::now();
    app.enqueue(vec![sample()], false, true);
    loop {
        app.clock();
        app.update(&mut g)?;
        if g.frame.is_some() {
            app.render(&mut g)?;
            break;
        }
        anyhow::ensure!(start.elapsed() < Duration::from_secs(5), "No decoded frame");
        std::thread::sleep(Duration::from_millis(1));
    }
    g.finish_batch()?;
    let video = start.elapsed().as_secs_f64() * 1000.;
    until(&mut app, &mut g, |a, _| a.state.position > 120)?;
    app.pause(true);
    until(&mut app, &mut g, |a, _| a.state.status == Status::Paused)?;
    app.resize(&mut g, 1920, 1080, 1.)?;
    let movie = render_batch(&mut app, &mut g, false)?;
    app.show(Panel::Prefs, Page::Glass as usize, Rect::default());
    app.panel.motion.direct(1.);
    let prefs = render_batch(&mut app, &mut g, false)?;
    app.hide(true);
    app.render(&mut g)?;
    app.show(Panel::Tracks(Kind::Sub), 0, Rect::default());
    let glass = render_batch(&mut app, &mut g, true)?;
    app.hide(true);
    large_queue(&mut app);
    let queue = render_batch(&mut app, &mut g, false)?;
    println!(
        "timing_ms,{init:.3},{first_view:.3},{video:.3},{movie:.3},{prefs:.3},{glass:.3},{queue:.3}"
    );
    Ok(())
}

// Render a walkthrough from the offscreen swap-chain substitute. Only frames
// from this app are sent to the encoder. No desktop or sound capture is used.
#[test]
#[ignore = "requires generated media, runtime and FFMPEG_EXE"]
fn walkthrough() -> Result<()> {
    use std::{
        io::Write,
        process::{Command as Process, Stdio},
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    let _com = engine::Apartment::new();
    let (mut app, mut g) = make(false)?;
    app.prefs.set(P::Volume, 35);
    app.prefs.set(P::Osd, 0);
    app.prefs.set(P::Hints, 0);
    app.system_motion = true;
    let names = [
        "A Lake at Sunset.mp4",
        "Dusk.mp4",
        "Northern Lights.mp4",
        "Sunlit Trail.mp4",
        "Valley Wind.mp4",
    ];
    let dir = build().join("rust-tests");
    let temp = dir.join("walkthrough.tmp.mp4");
    let ff = std::env::var_os("FFMPEG_EXE").unwrap_or_else(|| "ffmpeg".into());
    let mut job = Process::new(&ff)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-nostdin",
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "bgra",
            "-s",
            "1280x720",
            "-r",
            "60",
            "-i",
            "pipe:0",
            "-an",
            "-c:v",
            "libx264",
            "-preset",
            "fast",
            "-crf",
            "16",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
        ])
        .arg(&temp)
        .stdin(Stdio::piped())
        .spawn()?;
    let encoded = (|| -> Result<()> {
        let mut pipe = job.stdin.take().unwrap();
        let ctrl = Modifiers {
            ctrl: true,
            ..Default::default()
        };
        let mut start = Instant::now();
        for n in 0..960 {
            app.now = f64::from(n) * 1000. / 60.;
            app.update(&mut g)?;
            let target = match n {
                32 => A::Show(Panel::Menu, 0),
                121 => A::Browse(Purpose::Media),
                182 => {
                    let files = app
                        .browser
                        .files
                        .iter()
                        .map(|f| display_name(&f.path))
                        .collect::<Vec<_>>();
                    anyhow::ensure!(
                        !app.browser.pending && files == names,
                        "Use only the five generated samples"
                    );
                    app.key(&g, VK_A, ctrl, false, 0);
                    A::None
                }
                222 => A::Accept,
                282 | 462 => A::Show(Panel::Tracks(Kind::Sub), 0),
                341 => A::Show(Panel::Tracks(Kind::Audio), 0),
                384 => A::Show(Panel::Tracks(Kind::Video), 0),
                427 => A::Show(Panel::Tracks(Kind::Sub), 0),
                489 | 574 => A::Show(Panel::Queue, 0),
                521 => A::Tab(1),
                547 => A::Tab(2),
                546 if app.playing() => A::Play,
                604 => {
                    app.key(&g, VK_P, ctrl, false, 0);
                    A::None
                }
                654 => A::Prefs(Page::Glass),
                704 => A::TestGlass,
                757 => {
                    app.key(&g, VK_ESCAPE, Modifiers::default(), false, 0);
                    A::None
                }
                787 => A::Sidebar,
                830 => A::SideExpand,
                868 => A::SideView,
                _ => A::None,
            };
            if target != A::None {
                click(&mut app, &mut g, target, false)?;
                app.leave();
            }
            if n == 222 {
                anyhow::ensure!(app.queue.items.len() == 5, "Playlist not populated");
                let begin = Instant::now();
                while g.frame.is_none() || !app.ready {
                    app.now += 5.;
                    app.update(&mut g)?;
                    anyhow::ensure!(begin.elapsed() < Duration::from_secs(5), "No media");
                    std::thread::sleep(Duration::from_millis(5));
                }
                for path in app.queue.paths() {
                    app.thumbnail(&path, true);
                }
                start = Instant::now();
            }
            if n == 324 {
                anyhow::ensure!(app.state.tracks(Kind::Sub).len() >= 3, "Missing SRT tracks")
            }
            if n == 924 {
                anyhow::ensure!(
                    app.side.grid && app.side.expanded && app.side.visible.len() == 5,
                    "Library not shown"
                )
            }
            app.render(&mut g)?;
            pipe.write_all(&g.read()?)?;
            if (222..546).contains(&n) {
                let deadline = Duration::from_secs_f64(f64::from(n - 221) / 60.);
                std::thread::sleep(deadline.saturating_sub(start.elapsed()));
            }
        }
        Ok(())
    })();
    let status = job.wait()?;
    encoded?;
    anyhow::ensure!(status.success(), "Could not encode the walkthrough");
    let verify = Process::new(ff)
        .args(["-v", "error", "-xerror", "-i"])
        .arg(&temp)
        .args(["-f", "null", "-"])
        .status()?;
    anyhow::ensure!(verify.success(), "Invalid walkthrough");
    std::fs::rename(temp, dir.join("BettererPlayer.mp4"))?;
    Ok(())
}

#[test]
#[ignore = "requires generated media and runtime"]
fn library_transitions_preserve_content() -> Result<()> {
    let _com = engine::Apartment::new();
    let (mut app, mut g) = make(false)?;
    app.prefs.set(P::Thumbnails, 0);
    app.queue.add((0..400).map(|i| format!("Video {i}.mp4")));
    app.toggle_side(true);
    app.side.expanded = true;
    app.render(&mut g)?;
    app.scroll(Scroll::Side).set(61. * 43.);
    app.render(&mut g)?;
    let first = app.find(A::SideItem(61));
    assert!(first.valid());
    let bright_pixels = |buf: &[u8]| {
        let mut count = 0;
        for y in first.y as usize..first.bottom() as usize {
            let row = &buf[y * 1280 * 4..(y + 1) * 1280 * 4];
            for px in row[(first.x as usize) * 4..(first.right() as usize) * 4]
                .as_chunks::<4>()
                .0
            {
                if px[1] > 88 {
                    count += 1;
                }
            }
        }
        count
    };
    let before = bright_pixels(&g.read()?);
    assert!(before > 50);
    app.system_motion = true;
    click(&mut app, &mut g, A::SideView, false)?;
    // The old first row must still be visible underneath the new lens.
    assert!(bright_pixels(&g.read()?) > before / 2);
    assert!(app.side.grid && app.find(A::SideItem(61)).valid());
    app.now += 130.;
    app.render(&mut g)?;
    assert!(app.find(A::SideItem(61)).valid());
    app.now += 500.;
    app.update(&mut g)?;
    app.render(&mut g)?;
    assert!(app.previous_view.is_none());
    click(&mut app, &mut g, A::SideExpand, false)?;
    app.now += 120.;
    app.render(&mut g)?;
    assert!(app.find(A::SideItem(60)).valid());
    app.now += 500.;
    app.update(&mut g)?;
    app.render(&mut g)?;
    click(&mut app, &mut g, A::SideNav(Nav::Videos), false)?;
    assert_eq!(app.side.nav, Nav::Videos);
    assert!(app.previous_view.is_some());
    // Continue on the simulated timeline after waiting for the real reader.
    let navigated = app.now;
    until(&mut app, &mut g, |a, _| !a.side.busy)?;
    app.now = navigated + 500.;
    app.update(&mut g)?;
    app.render(&mut g)?;
    assert_eq!(app.side.files.len(), 5);
    assert!(app.previous_view.is_none());
    assert_eq!(app.queue.items.len(), 400);
    Ok(())
}

#[test]
#[ignore = "requires a Direct3D 11 hardware adapter and generated samples"]
fn direct_video_ui() -> Result<()> {
    let _com = engine::Apartment::new();
    let (mut app, mut g) = make(false)?;
    app.engine.gpu_available = true;
    app.open_files(vec![sample()], false);
    until(&mut app, &mut g, |a, g| {
        g.frame.is_some() && a.state.position > 500 && a.state.selected(Kind::Sub) >= 0
    })?;
    assert!(g.frame.as_ref().unwrap().surface.is_some());
    snap(&mut app, &mut g, "gpu-video")?;
    let image = build().join("rust-tests/gpu-snapshot.png");
    g.snapshot(&image, true)?;
    assert!(image.metadata()?.len() > 30000);
    app.show(Panel::Tracks(Kind::Sub), 0, Rect::default());
    snap(&mut app, &mut g, "gpu-subs")?;
    app.hide(true);
    app.pause(true);
    until(&mut app, &mut g, |a, _| a.state.status == Status::Paused)?;
    app.engine
        .output
        .failed
        .store(true, std::sync::atomic::Ordering::Release);
    until(&mut app, &mut g, |a, g| {
        g.frame.as_ref().is_some_and(|f| f.surface.is_none()) && a.state.status == Status::Paused
    })?;
    assert!(!app.engine.gpu_available);
    assert!(app.prefs.on(P::GpuVideo));
    Ok(())
}
