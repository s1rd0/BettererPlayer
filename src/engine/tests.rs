//! Integration cases use generated, local, silent media only.
use super::*;
use std::path::PathBuf;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("build")
}
fn sample() -> String {
    root()
        .join("samples/A Lake at Sunset.mp4")
        .display()
        .to_string()
}
fn engine() -> Engine {
    Engine::new(
        Some(&Path::new(env!("CARGO_MANIFEST_DIR")).join("dist/runtime")),
        true,
        0,
    )
    .unwrap()
}
fn until(engine: &Engine, condition: impl Fn(&State) -> bool) -> State {
    let start = Instant::now();
    loop {
        let state = engine.state();
        assert_ne!(state.status, Status::Error, "{state:?}");
        if condition(&state) {
            return state;
        }
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "Timeout: {state:?}"
        );
        thread::sleep(Duration::from_millis(6));
    }
}
#[test]
#[ignore = "requires generated media and runtime"]
fn playback() {
    let _com = Apartment::new();
    let mut engine = engine();
    let mut s = Settings::default();
    s.set(P::AllowNetwork, 0);
    assert!(
        engine
            .open(Source::file("https://example.invalid"), &s)
            .is_err()
    );
    assert!(engine.open(Source::file("vlc://quit"), &s).is_err());
    let mut times = vec![];
    for _ in 0..6 {
        let started = Instant::now();
        engine.open(Source::file(&sample()), &s).unwrap();
        until(&engine, |_| engine.output.produced() > 0);
        times.push(started.elapsed().as_millis());
        let old = engine.output.clone();
        engine.stop();
        assert!(!Arc::ptr_eq(&old, &engine.output));
        assert!(engine.output.consume().is_none());
    }
    println!("Open to first decoded frame (ms): {times:?}");
    assert!(times.iter().all(|&t| t < 2000));
    engine.open(Source::file(&sample()), &s).unwrap();
    let state = until(&engine, |v| {
        v.status == Status::Playing
            && v.seekable
            && v.tracks(Kind::Sub).iter().filter(|r| r.id >= 0).count() >= 2
    });
    assert_eq!(state.details.width, 1280);
    assert!(state.length > 7200);
    assert!(!engine.presets.is_empty());
    let subs = state
        .tracks(Kind::Sub)
        .iter()
        .filter(|r| r.id >= 0)
        .collect::<Vec<_>>();
    println!("Subtitles: {subs:?}");
    assert!(subs.iter().any(|r| r.name.ends_with(".pl.srt")));
    engine.send(Command::Attach(Kind::Sub, subs[0].external.clone()));
    engine.send(Command::Select(Kind::Sub, -1));
    until(&engine, |v| v.selected(Kind::Sub) == -1);
    engine.send(Command::Select(Kind::Sub, subs[1].id));
    until(&engine, |v| v.selected(Kind::Sub) == subs[1].id);
    engine.send(Command::Seek(7200));
    until(&engine, |v| v.position >= 6800);
    engine.send(Command::Pause(true));
    let before = until(&engine, |v| v.status == Status::Paused);
    engine.send(Command::Select(Kind::Sub, subs[0].id));
    until(&engine, |v| {
        v.status == Status::Paused && v.selected(Kind::Sub) == subs[0].id
    });
    thread::sleep(Duration::from_millis(280));
    assert!((engine.state().position - before.position).abs() < 500);
    assert_eq!(
        engine.state().tracks(Kind::Sub).len(),
        state.tracks(Kind::Sub).len()
    );
    engine.send(Command::Seek(3200));
    engine.send(Command::Pause(false));
    until(&engine, |v| {
        v.status == Status::Playing && v.position < 4600
    });
    s.set(P::SubBold, 1);
    s.set(P::SubColor, 1);
    s.set(P::SubBack, 40);
    s.set(P::SubSize, 3);
    s.set(P::Speed, 150);
    s.eq = engine.presets[2].bands;
    s.set(P::EqOn, 1);
    let mut source = Source::file(&sample());
    source.time = 2100;
    engine.open(source, &s).unwrap();
    until(&engine, |v| {
        v.status == Status::Playing && v.position >= 1900 && engine.output.produced() > 1
    });
    engine.stop();
}
#[test]
#[ignore = "requires generated media and runtime"]
fn thumbnails() {
    let _com = Apartment::new();
    let engine = engine();
    let thumbs = engine.thumbnails();
    assert!(!thumbs.request("https://example.invalid/live.mp4", true, None));
    for position in [None, Some(3000)] {
        assert!(thumbs.request(&sample(), true, position));
        let start = Instant::now();
        loop {
            if let Some(task) = thumbs.poll().next() {
                assert!(task.duration > 0);
                assert_eq!(task.position, position);
                let frame = task.frame.expect("preview image");
                assert_eq!((frame.width, frame.height), (320, 180));
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(5));
            thread::sleep(Duration::from_millis(10));
        }
    }
}
#[test]
#[ignore = "requires generated stress media and runtime"]
fn high_resolution_and_multitrack() {
    let _com = Apartment::new();
    let mut engine = engine();
    let s = Settings::default();
    for (name, width) in [
        ("1080p60 H264.mp4", 1920),
        ("4K H264.mp4", 3840),
        ("Rozdziały filmu.mkv", 1280),
        ("Próba audio.wav", 0),
    ] {
        let path = root().join("stress").join(name);
        engine
            .open(Source::file(&path.display().to_string()), &s)
            .unwrap();
        let state = until(&engine, |v| {
            v.status == Status::Playing && v.position > 200 && v.details.width == width
        });
        println!(
            "{name}: {}x{}, {:.2} fps, {} channels, {} chapters",
            state.details.width,
            state.details.height,
            state.details.fps,
            state.details.channels,
            state.details.chapters.len()
        );
        if width > 0 {
            assert_eq!(engine.output.consume().unwrap().width, width)
        } else {
            assert!(state.details.channels > 0)
        }
        if name.ends_with("mkv") {
            assert!(state.details.chapters.len() >= 2);
            let audio = state
                .tracks(Kind::Audio)
                .iter()
                .filter(|r| r.id >= 0)
                .collect::<Vec<_>>();
            assert!(audio.len() >= 2);
            engine.send(Command::Select(Kind::Audio, audio[1].id));
            until(&engine, |v| v.selected(Kind::Audio) == audio[1].id);
            engine.send(Command::Chapter(1));
            until(&engine, |v| v.chapter == 1);
        }
    }
}
#[test]
#[ignore = "requires generated media and runtime"]
fn conversion() {
    let _com = Apartment::new();
    let mut engine = engine();
    let dir = root().join(format!("conversion-{}", fastrand::u64(..)));
    std::fs::create_dir(&dir).unwrap();
    for (format, ext) in [(0, "mp4"), (1, "mp3"), (2, "wav")] {
        let file = dir.join(format!("Próba.{ext}"));
        let mut job = engine.convert(Path::new(&sample()), &file, format).unwrap();
        let start = Instant::now();
        loop {
            if let Some(result) = job.poll() {
                result.unwrap();
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(40));
            thread::sleep(Duration::from_millis(15));
        }
        assert_eq!(job.progress(), 1.0);
        assert!(file.metadata().unwrap().len() > 1024);
        assert!(engine.convert(Path::new(&sample()), &file, format).is_err());
        engine
            .open(
                Source::file(&file.display().to_string()),
                &Settings::default(),
            )
            .unwrap();
        let state = until(&engine, |s| {
            s.status == Status::Playing && s.details.channels > 0
        });
        assert_eq!(state.details.width > 0, format == 0);
        engine.stop();
    }
    drop(engine);
    for f in std::fs::read_dir(&dir).unwrap() {
        std::fs::remove_file(f.unwrap().path()).unwrap()
    }
    std::fs::remove_dir(dir).unwrap();
}

#[test]
#[ignore = "requires a Direct3D 11 hardware adapter and generated samples"]
fn direct_surface() {
    let _com = Apartment::new();
    let mut engine = engine();
    engine.gpu_available = true;
    let s = Settings::default();
    engine.open(Source::file(&sample()), &s).unwrap();
    let state = until(&engine, |_| engine.output.produced() > 3);
    let frame = engine.output.consume().unwrap();
    assert!(frame.surface.is_some(), "Direct3D 11 not active: {state:?}");
    assert!(frame.bytes().is_empty());
    assert_eq!((frame.width, frame.height), (1280, 720));
    assert!(!engine.output.failed.load(Ordering::Acquire));
    engine.stop();
}
