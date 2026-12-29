//! Background metadata, thumbnail and conversion work. The foreground
//! playback instance can change its subtitle style without disrupting jobs.
use super::{
    Apartment, Frame, Instance, Output, Status,
    session::{Media, Player},
};
use crate::{
    files::{is_url, kind},
    settings::{rename_new, tr},
};
use anyhow::{Result, bail, ensure};
use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Preview {
    pub path: String,
    pub position: Option<i64>,
    pub picture: bool,
    pub duration: i64,
    pub frame: Option<Arc<Frame>>,
}
#[derive(Default)]
struct Schedule {
    work: Mutex<VecDeque<Preview>>,
    wake: Condvar,
    generation: AtomicU64,
    hover: AtomicU64,
    quit: AtomicBool,
}
pub struct Thumbnails {
    schedule: Arc<Schedule>,
    rx: mpsc::Receiver<(u64, u64, Preview)>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Thumbnails {
    pub(super) fn new(base: Arc<Instance>) -> Self {
        let schedule = Arc::new(Schedule::default());
        let jobs = schedule.clone();
        let (tx, rx) = mpsc::channel();
        let worker = thread::spawn(move || {
            let _com = Apartment::new();
            loop {
                let mut queue = jobs.work.lock().unwrap();
                while queue.is_empty() && !jobs.quit.load(Ordering::Acquire) {
                    queue = jobs.wake.wait(queue).unwrap()
                }
                if jobs.quit.load(Ordering::Acquire) {
                    break;
                }
                let generation = jobs.generation.load(Ordering::Acquire);
                let hover = jobs.hover.load(Ordering::Acquire);
                let mut task = queue.pop_front().unwrap();
                drop(queue);
                let scrubbing = task.position.is_some();
                let stale = || {
                    jobs.quit.load(Ordering::Relaxed)
                        || generation != jobs.generation.load(Ordering::Relaxed)
                        || scrubbing && hover != jobs.hover.load(Ordering::Relaxed)
                };
                let _ = decode(&base, &mut task, &stale);
                if !stale() && tx.send((generation, hover, task)).is_err() {
                    break;
                }
            }
        });
        Self {
            schedule,
            rx,
            worker: Some(worker),
        }
    }
    pub fn request(&self, path: &str, picture: bool, position: Option<i64>) -> bool {
        if is_url(path) || path.starts_with(r"\\") || !kind(path).playable() {
            return false;
        }
        let mut jobs = self.schedule.work.lock().unwrap();
        let req = Preview {
            path: path.to_string(),
            position,
            picture,
            ..Preview::default()
        };
        if position.is_some() {
            self.schedule.hover.fetch_add(1, Ordering::Release);
            jobs.retain(|p| p.position.is_none());
            jobs.push_front(req);
        } else {
            if let Some(task) = jobs
                .iter_mut()
                .find(|p| p.position.is_none() && p.path == path)
            {
                task.picture |= picture;
                return true;
            }
            if jobs.len() >= 120 {
                return false;
            }
            if jobs.len() < 16 {
                jobs.push_back(req)
            } else {
                let priority = usize::from(jobs[0].position.is_some());
                jobs.insert(priority, req);
            }
        }
        self.schedule.wake.notify_one();
        true
    }
    pub fn cancel(&self) {
        let mut work = self.schedule.work.lock().unwrap();
        self.schedule.generation.fetch_add(1, Ordering::Release);
        work.clear();
    }
    pub fn poll(&self) -> impl Iterator<Item = Preview> + '_ {
        self.rx.try_iter().filter_map(|(id, hover, task)| {
            (id == self.schedule.generation.load(Ordering::Acquire)
                && (task.position.is_none()
                    || hover == self.schedule.hover.load(Ordering::Acquire)))
            .then_some(task)
        })
    }
}
impl Drop for Thumbnails {
    fn drop(&mut self) {
        self.schedule.quit.store(true, Ordering::Release);
        self.cancel();
        self.schedule.wake.notify_one();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
fn decode(base: &Arc<Instance>, task: &mut Preview, stale: &impl Fn() -> bool) -> Result<()> {
    if stale() || !Path::new(&task.path).is_file() {
        return Ok(());
    }
    let media = Media::new(base.clone(), &task.path)?;
    let api = &base.api;
    let mut height = 180;
    if task.position.is_none() {
        unsafe {
            if (api.media_parse_with_options)(media.raw, 0, 1000) == 0 {
                let deadline = Instant::now() + Duration::from_millis(1200);
                while (api.media_get_parsed_status)(media.raw) == 0
                    && !stale()
                    && Instant::now() < deadline
                {
                    thread::sleep(Duration::from_millis(8))
                }
                if (api.media_get_parsed_status)(media.raw) == 0 {
                    (api.media_parse_stop)(media.raw)
                }
            }
            task.duration = (api.media_get_duration)(media.raw).max(0);
        }
        if stale() || !task.picture {
            return Ok(());
        }
        let d = media.info();
        if d.width == 0 {
            return Ok(());
        }
        // Decoder planes can include padding. Use the visible media dimensions.
        height = (320.0 * d.height as f32 / (d.width as f32 * d.sar))
            .round()
            .clamp(24., 480.) as u32;
    }
    for opt in [
        "no-audio",
        "no-spu",
        "no-sub-autodetect-file",
        "avcodec-hw=none",
        "no-input-repeat",
    ] {
        media.option(opt)?
    }
    let mut target = Output::default();
    target.thumbnail = Some(height);
    let mail = Arc::new(target);
    let mut player = Player::new(media, Some(mail.clone()))?;
    player.start()?;
    let deadline = Instant::now() + Duration::from_millis(1550);
    let mut mark = None;
    while !stale() && Instant::now() < deadline {
        let state = player.status();
        if matches!(state, Status::Error | Status::Ended | Status::Stopped) {
            break;
        }
        if state == Status::Playing
            && mark.is_none()
            && unsafe { (api.media_player_is_seekable)(player.raw) } != 0
        {
            mark = Some(mail.produced());
            let length = unsafe { (api.media_player_get_length)(player.raw) }.max(0);
            if task.duration == 0 {
                task.duration = length
            }
            let time = task.position.unwrap_or(length / 5).min(length - 160).max(0);
            unsafe { (api.media_player_set_time)(player.raw, time) }
        }
        if mail.produced() >= mark.unwrap_or_default() + 2 {
            break;
        }
        thread::sleep(Duration::from_millis(7));
    }
    if !stale() {
        task.frame = mail.consume();
    }
    Ok(())
}

pub struct Conversion {
    cancel: Arc<AtomicBool>,
    percent: Arc<AtomicU32>,
    job: Option<thread::JoinHandle<Result<()>>>,
}
impl Conversion {
    pub(super) fn start(
        base: Arc<Instance>,
        input: &Path,
        output: &Path,
        format: u8,
    ) -> Result<Self> {
        ensure!(
            input.is_absolute()
                && output.is_absolute()
                && input.is_file()
                && kind(input).playable()
                && !output.try_exists()?,
            "{}",
            tr("Choose an input file and a new output file name.")
        );
        let dest = output.with_file_name(format!("bp-{:016x}.part", fastrand::u64(..)));
        let name = dest.display().to_string().replace('\\', "/");
        ensure!(
            !name.contains(['"', '\'', '\r', '\n', '{', '}']) && !dest.try_exists()?,
            "{}",
            tr("Choose a path without quotes or braces.")
        );
        let (chain, mux) = match format {
            0 => (
                "vcodec=h264,vb=4000,acodec=mp4a,ab=192,channels=2,samplerate=48000",
                "mp4",
            ),
            1 => (
                "vcodec=none,acodec=mp3,ab=192,channels=2,samplerate=44100",
                "raw",
            ),
            _ => ("vcodec=none,acodec=s16l,channels=2,samplerate=48000", "wav"),
        };
        let option =
            format!("sout=#transcode{{{chain}}}:std{{access=file,mux={mux},dst='{name}'}}");
        let percent = Arc::new(AtomicU32::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let input = input.display().to_string();
        let output = output.to_owned();
        let (progress, stop) = (percent.clone(), cancel.clone());
        let job = thread::spawn(move || {
            let _com = Apartment::new();
            let temp = Temporary(dest);
            let media = Media::new(base.clone(), &input)?;
            for opt in [
                &option,
                "no-sout-all",
                "no-sout-spu",
                "no-sub-autodetect-file",
            ] {
                media.option(opt)?
            }
            if format != 0 {
                media.option("no-video")?
            }
            let mut player = Player::new(media, None)?;
            player.start()?;
            loop {
                if stop.load(Ordering::Acquire) {
                    bail!("Cancelled")
                }
                let position = unsafe { (base.api.media_player_get_position)(player.raw) };
                progress.store((position * 1000.).clamp(0., 999.) as u32, Ordering::Release);
                match player.status() {
                    Status::Ended => break,
                    Status::Error | Status::Stopped => bail!(
                        "{}",
                        tr("Could not save the output. Check the format and folder.")
                    ),
                    _ => thread::sleep(Duration::from_millis(35)),
                }
            }
            drop(player);
            ensure!(
                !stop.load(Ordering::Acquire) && temp.0.metadata()?.len() > 32,
                "{}",
                tr("Could not save the output. Check the format and folder.")
            );
            rename_new(&temp.0, &output)?;
            progress.store(1000, Ordering::Release);
            Ok(())
        });
        Ok(Self {
            cancel,
            percent,
            job: Some(job),
        })
    }
    pub fn progress(&self) -> f32 {
        self.percent.load(Ordering::Acquire) as f32 / 1000.
    }
    pub fn poll(&mut self) -> Option<Result<()>> {
        if !self.job.as_ref()?.is_finished() {
            return None;
        }
        Some(
            self.job
                .take()?
                .join()
                .unwrap_or_else(|_| Err(anyhow::anyhow!("Conversion interrupted"))),
        )
    }
}
struct Temporary(PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
impl Drop for Conversion {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
        if let Some(job) = self.job.take() {
            let _ = job.join();
        }
    }
}
