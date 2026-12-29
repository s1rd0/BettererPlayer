#![windows_subsystem = "windows"]
mod engine;
mod files;
mod render;
mod runtime;
mod settings;
mod ui;
mod window;
use std::{path::PathBuf, process::ExitCode};
use windows_sys::Win32::System::LibraryLoader::{
    LOAD_LIBRARY_SEARCH_SYSTEM32, LOAD_LIBRARY_SEARCH_USER_DIRS, SetDefaultDllDirectories,
};

fn main() -> ExitCode {
    // SAFETY: this is the single-threaded startup path. Do not mix our
    // bundled playback engine with another VLC installation on the host.
    unsafe {
        std::env::remove_var("VLC_PLUGIN_PATH");
        std::env::remove_var("VLC_DATA_PATH");
        SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32 | LOAD_LIBRARY_SEARCH_USER_DIRS);
    }
    let _com = engine::Apartment::new();
    let mut args = std::env::args_os().skip(1);
    let mut files = vec![];
    let (mut warp, mut welcome, mut test, mut check) = (false, false, false, false);
    let mut dir = None;
    let mut profile = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--check-runtime") => check = true,
            Some("--window-test") => test = true,
            Some("--warp") => warp = true,
            Some("--welcome") => welcome = true,
            Some("--profile-dir") => {
                let Some(path) = args.next().map(PathBuf::from).filter(|p| p.is_absolute()) else {
                    return ExitCode::from(2);
                };
                profile = Some(path);
            }
            Some("--vlc-dir") => {
                dir = args.next().map(PathBuf::from);
                if dir.is_none() {
                    return ExitCode::from(2);
                }
            }
            Some("--") => {
                files.extend(args.map(|x| x.to_string_lossy().to_string()));
                break;
            }
            Some(s) if s.starts_with("--") => return ExitCode::from(2),
            _ => files.push(arg.to_string_lossy().to_string()),
        }
    }
    let result = if check {
        let Some(file) = files.first() else {
            return ExitCode::from(2);
        };
        engine::check(dir.as_deref(), file.as_ref())
    } else {
        if test && (files.len() != 1 || !std::path::Path::new(&files[0]).is_file()) {
            return ExitCode::from(2);
        }
        window::run(dir.as_deref(), profile, files, warp, welcome, test)
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            if test || check {
                eprintln!("{e:#}")
            } else {
                window::report(&e)
            }
            ExitCode::from(if check { 3 } else { 1 })
        }
    }
}
