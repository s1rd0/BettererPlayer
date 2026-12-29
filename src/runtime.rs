//! Choose the bundled engine before the first libVLC call. Standalone builds
//! never inspect a Downloads directory, a system VLC installation or the web.
use anyhow::Result;
use std::path::{Path, PathBuf};

pub fn resolve(explicit: Option<&Path>, diagnostic: bool) -> Result<PathBuf> {
    // A replacement engine is always an explicit choice.
    if let Some(path) = explicit {
        return Ok(std::path::absolute(path)?);
    }
    #[cfg(feature = "standalone")]
    {
        embedded::prepare(diagnostic)
    }
    #[cfg(not(feature = "standalone"))]
    {
        let _ = diagnostic;
        Ok(std::env::current_exe()?.with_file_name("runtime"))
    }
}

#[cfg(feature = "standalone")]
mod embedded {
    use crate::settings::tr;
    use anyhow::{Context, Result, ensure};
    use flate2::read::DeflateDecoder;
    use sha2::{Digest, Sha256};
    use std::{
        collections::BTreeSet,
        fs::{self, File, OpenOptions},
        io::{self, Read, Write},
        os::windows::fs::{MetadataExt, OpenOptionsExt},
        path::{Component, Path, PathBuf},
        sync::atomic::{AtomicUsize, Ordering},
        thread,
        time::{Duration, Instant},
    };
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
    };

    struct Entry {
        name: &'static str,
        hash: [u8; 32],
        size: usize,
        offset: usize,
        end: usize,
    }
    include!(concat!(env!("OUT_DIR"), "/catalog.rs"));
    static DATA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/runtime.bin"));

    fn directory(path: &Path) -> Result<()> {
        match fs::create_dir(path) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
        let m = fs::symlink_metadata(path)?;
        ensure!(
            m.is_dir() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0,
            "Invalid runtime directory: {}",
            path.display()
        );
        Ok(())
    }

    // Exclusive Windows sharing handles simultaneous launches and is released
    // by the OS even if a process exits during extraction. The file is empty.
    fn lock(path: &Path) -> Result<File> {
        let start = Instant::now();
        loop {
            let open = OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .share_mode(0)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
                .open(path);
            match open {
                Ok(file) => return Ok(file),
                Err(e)
                    if matches!(e.raw_os_error(), Some(32 | 33))
                        && start.elapsed() < Duration::from_secs(60) =>
                {
                    thread::sleep(Duration::from_millis(40));
                }
                Err(e) => return Err(e.into()),
            }
        }
    }

    fn intact(entry: &Entry, target: &Path) -> Result<bool> {
        let m = match fs::symlink_metadata(target) {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e.into()),
        };
        ensure!(
            m.is_file() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0,
            "Unexpected object in runtime"
        );
        if m.len() != entry.size as u64 {
            return Ok(false);
        }
        let file = File::open(target)?;
        let mut digest = Sha256::new();
        let mut buffer = [0; 65536];
        let mut reader = file.take(entry.size as u64 + 1);
        loop {
            let n = reader.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            digest.update(&buffer[..n]);
        }
        Ok(<[u8; 32]>::from(digest.finalize()) == entry.hash)
    }

    fn install(entry: &Entry, root: &Path) -> Result<()> {
        let target = root.join(entry.name);
        if intact(entry, &target)? {
            return Ok(());
        }
        // Decode and verify the embedded bytes before creating any file.
        let compressed = DATA
            .get(entry.offset..entry.end)
            .context("Invalid runtime range")?;
        let mut bytes = Vec::with_capacity(entry.size);
        DeflateDecoder::new(compressed)
            .take(entry.size as u64 + 1)
            .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() == entry.size && <[u8; 32]>::from(Sha256::digest(&bytes)) == entry.hash,
            "{}",
            tr("This copy of Betterer Player is damaged. Download the EXE again.")
        );
        let temp = target.with_file_name(format!(".bp-{:016x}.tmp", fastrand::u64(..)));
        let mut file = File::create_new(&temp)?;
        let result = (|| -> io::Result<()> {
            file.write_all(&bytes)?;
            drop(file);
            fs::rename(&temp, &target)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        Ok(result?)
    }

    pub(super) fn prepare(diagnostic: bool) -> Result<PathBuf> {
        let isolated = diagnostic
            .then(|| std::env::var_os("BETTERER_TEST_CACHE"))
            .flatten()
            .map(PathBuf::from);
        let base = isolated.unwrap_or_else(crate::window::local_data);
        ensure!(
            base.is_absolute(),
            "{}",
            tr("Cannot locate the user profile.")
        );
        open(&base).with_context(|| tr("Could not prepare the built-in player. Check free space and write access to Local AppData."))
    }

    fn open(base: &Path) -> Result<PathBuf> {
        let app = base.join("BettererPlayer");
        let store = app.join("engines");
        let root = store.join(BUNDLE);
        for dir in [&app, &store, &root] {
            directory(dir)?;
        }
        let _guard = lock(&store.join(format!("{BUNDLE}.lock")))?;
        // Create parents in order, never following a directory junction.
        let mut parents = BTreeSet::new();
        for entry in ENTRIES {
            let path = Path::new(entry.name);
            ensure!(
                path.components().all(|p| matches!(p, Component::Normal(_))),
                "Invalid runtime path"
            );
            for parent in path.ancestors().skip(1) {
                if !parent.as_os_str().is_empty() {
                    parents.insert(parent);
                }
            }
        }
        for parent in parents {
            directory(&root.join(parent))?;
        }
        // Verification and first-use extraction run in a bounded pool off
        // the UI thread. Already valid files keep their timestamps.
        let next = AtomicUsize::new(0);
        let workers = thread::available_parallelism().map_or(2, |n| n.get().min(4));
        thread::scope(|scope| -> Result<()> {
            let jobs: Vec<_> = (0..workers)
                .map(|_| {
                    scope.spawn(|| -> Result<()> {
                        while let Some(entry) = ENTRIES.get(next.fetch_add(1, Ordering::Relaxed)) {
                            install(entry, &root).with_context(|| entry.name)?;
                        }
                        Ok(())
                    })
                })
                .collect();
            for job in jobs {
                job.join()
                    .map_err(|_| anyhow::anyhow!("Runtime initialization failed"))??;
            }
            Ok(())
        })?;
        Ok(root)
    }
}
