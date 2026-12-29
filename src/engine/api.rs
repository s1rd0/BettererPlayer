//! The subset of the libVLC 3.0 C ABI used by this player (Windows x64).
//! The function table retains its module until all players have been released.
use crate::settings::tr;
use anyhow::{Context, Result, bail, ensure};
use std::{
    ffi::{CStr, OsString, c_char, c_void},
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    ptr,
};
use windows_sys::{
    Win32::{
        Foundation::{FreeLibrary, HMODULE},
        System::LibraryLoader::*,
    },
    core::w,
};

pub type Handle = *mut c_void;
pub type Text = *const c_char;
pub type Lock = unsafe extern "C" fn(Handle, *mut Handle) -> Handle;
pub type Unlock = unsafe extern "C" fn(Handle, Handle, *const Handle);
pub type Display = unsafe extern "C" fn(Handle, Handle);
pub type Format =
    unsafe extern "C" fn(*mut Handle, *mut c_char, *mut u32, *mut u32, *mut u32, *mut u32) -> u32;
pub type Clean = unsafe extern "C" fn(Handle);

#[repr(C)]
pub struct TrackDescription {
    pub id: i32,
    pub name: Text,
    pub next: *mut Self,
}
#[repr(C)]
pub struct ChapterDescription {
    pub time: i64,
    duration: i64,
    pub name: Text,
}
#[repr(C)]
pub struct Device {
    pub next: *mut Self,
    pub id: Text,
    pub name: Text,
}
#[repr(C)]
pub struct Slave {
    pub uri: Text,
    pub kind: i32,
    priority: u32,
}
#[repr(C)]
pub struct MediaTrack {
    pub codec: u32,
    original: u32,
    id: i32,
    pub kind: i32,
    profile: i32,
    level: i32,
    pub data: Handle,
    bitrate: u32,
    language: Text,
    description: Text,
}
#[repr(C)]
pub struct VideoTrack {
    pub height: u32,
    pub width: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub fps_num: u32,
    pub fps_den: u32,
}
#[repr(C)]
pub struct AudioTrack {
    pub channels: u32,
    pub rate: u32,
}
#[repr(C)]
#[derive(Default, Debug, Clone, Copy)]
pub struct Stats {
    pub read: i32,
    pub input_rate: f32,
    pub demux: i32,
    pub demux_rate: f32,
    pub corrupted: i32,
    pub discontinuity: i32,
    pub video: i32,
    pub audio: i32,
    pub displayed: i32,
    pub lost: i32,
    pub played_audio: i32,
    pub lost_audio: i32,
    pub sent_packets: i32,
    pub sent_bytes: i32,
    pub send_bitrate: f32,
}
#[repr(C)]
pub struct Dialogs {
    pub error: unsafe extern "C" fn(Handle, Text, Text),
    pub login: unsafe extern "C" fn(Handle, Handle, Text, Text, Text, bool),
    pub question: unsafe extern "C" fn(Handle, Handle, Text, Text, i32, Text, Text, Text),
    pub progress: Option<unsafe extern "C" fn(Handle, Handle, Text, Text, bool, f32, Text)>,
    pub cancel: unsafe extern "C" fn(Handle, Handle),
    pub update: Option<unsafe extern "C" fn(Handle, Handle, f32, Text)>,
}

struct Module(HMODULE);
impl Drop for Module {
    fn drop(&mut self) {
        unsafe {
            FreeLibrary(self.0);
        }
    }
}
// SAFETY: LoadLibraryExW creates a process-wide, immutable module reference.
// The final reference can be dropped on any thread.
unsafe impl Send for Module {}
unsafe impl Sync for Module {}
fn module_path(h: HMODULE) -> Result<PathBuf> {
    ensure!(!h.is_null(), "Cannot resolve the module path.");
    let mut buffer = vec![0; 32768];
    let len = unsafe { GetModuleFileNameW(h, buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    ensure!(
        len > 0 && len < buffer.len(),
        "Cannot resolve the module path."
    );
    Ok(PathBuf::from(OsString::from_wide(&buffer[..len])).canonicalize()?)
}
macro_rules! bindings{
    ($($name:ident($($arg:ty),*) $(-> $out:ty)?;)+)=>{
        pub struct Api{
            _module:Module,pub indexed:bool,
            $(pub $name:unsafe extern "C" fn($($arg),*)$(->$out)?,)+
        }
        impl Api{
            fn resolve(module:Module,indexed:bool)->Result<Self>{
                // SAFETY: the declarations below match the 3.0 headers.
                // All functions use the x64 C ABI and are checked for presence.
                let table=Self{
                    $($name:unsafe{
                        let symbol=concat!("libvlc_",stringify!($name),"\0");
                        let address=GetProcAddress(module.0,symbol.as_ptr()).with_context(||format!("Missing libVLC function {}",stringify!($name)))?;
                        std::mem::transmute::<unsafe extern "system" fn()->isize,unsafe extern "C" fn($($arg),*)$(->$out)?>(address)
                    },)+
                    _module:module,indexed
                };
                ensure!(table.version().starts_with("3.0."),"{}",tr("This player requires libVLC 3.0 x64."));
                Ok(table)
            }
        }
    }
}
bindings! {
    get_version()->Text;
    errmsg()->Text;
    free(Handle);
    new(i32,*const Text)->Handle;
    release(Handle);
    set_user_agent(Handle,Text,Text);
    dialog_set_callbacks(Handle,*const Dialogs,Handle);
    dialog_dismiss(Handle)->i32;
    media_new_path(Handle,Text)->Handle;
    media_new_location(Handle,Text)->Handle;
    media_release(Handle);
    media_add_option(Handle,Text);
    media_get_mrl(Handle)->*mut c_char;
    media_get_meta(Handle,i32)->*mut c_char;
    media_tracks_get(Handle,*mut *mut *mut MediaTrack)->u32;
    media_tracks_release(*mut *mut MediaTrack,u32);
    media_slaves_get(Handle,*mut *mut *mut Slave)->u32;
    media_slaves_release(*mut *mut Slave,u32);
    media_get_stats(Handle,*mut Stats)->i32;
    media_get_duration(Handle)->i64;
    media_parse_with_options(Handle,i32,i32)->i32;
    media_get_parsed_status(Handle)->i32;
    media_parse_stop(Handle);
    media_player_new(Handle)->Handle;
    media_player_release(Handle);
    media_player_set_media(Handle,Handle);
    media_player_play(Handle)->i32;
    media_player_stop(Handle);
    media_player_set_pause(Handle,i32);
    media_player_get_state(Handle)->i32;
    media_player_get_length(Handle)->i64;
    media_player_get_time(Handle)->i64;
    media_player_set_time(Handle,i64);
    media_player_get_position(Handle)->f32;
    media_player_set_rate(Handle,f32)->i32;
    media_player_is_seekable(Handle)->i32;
    media_player_next_frame(Handle);
    media_player_add_slave(Handle,i32,Text,bool)->i32;
    media_player_get_chapter(Handle)->i32;
    media_player_get_chapter_count(Handle)->i32;
    media_player_set_chapter(Handle,i32);
    media_player_get_full_chapter_descriptions(Handle,i32,*mut *mut *mut ChapterDescription)->i32;
    chapter_descriptions_release(*mut *mut ChapterDescription,u32);
    media_player_get_title_count(Handle)->i32;
    media_player_set_title(Handle,i32);
    media_player_get_title(Handle)->i32;
    media_player_navigate(Handle,u32);
    video_set_callbacks(Handle,Lock,Option<Unlock>,Display,Handle);
    video_set_format_callbacks(Handle,Format,Clean);
    video_get_spu_description(Handle)->*mut TrackDescription;
    video_get_spu(Handle)->i32;
    video_set_spu(Handle,i32)->i32;
    video_set_spu_delay(Handle,i64)->i32;
    video_get_track_description(Handle)->*mut TrackDescription;
    video_get_track(Handle)->i32;
    video_set_track(Handle,i32)->i32;
    video_set_adjust_int(Handle,i32,i32);
    video_set_adjust_float(Handle,i32,f32);
    video_set_deinterlace(Handle,Text);
    audio_get_track_description(Handle)->*mut TrackDescription;
    audio_get_track(Handle)->i32;
    audio_set_track(Handle,i32)->i32;
    audio_set_volume(Handle,i32)->i32;
    audio_set_mute(Handle,i32);
    audio_set_delay(Handle,i64)->i32;
    audio_output_device_enum(Handle)->*mut Device;
    audio_output_device_list_release(*mut Device);
    audio_output_device_set(Handle,Text,Text);
    audio_output_device_get(Handle)->*mut c_char;
    audio_set_channel(Handle,i32)->i32;
    track_description_list_release(*mut TrackDescription);
    audio_equalizer_new()->Handle;
    audio_equalizer_new_from_preset(u32)->Handle;
    audio_equalizer_get_preset_count()->u32;
    audio_equalizer_get_preset_name(u32)->Text;
    audio_equalizer_get_band_frequency(u32)->f32;
    audio_equalizer_get_preamp(Handle)->f32;
    audio_equalizer_get_amp_at_index(Handle,u32)->f32;
    audio_equalizer_set_amp_at_index(Handle,f32,u32)->i32;
    audio_equalizer_set_preamp(Handle,f32)->i32;
    audio_equalizer_release(Handle);
    media_player_set_equalizer(Handle,Handle)->i32;
}
impl Api {
    pub fn load(directory: Option<&Path>) -> Result<Self> {
        let dir = if let Some(path) = directory {
            std::path::absolute(path)?
        } else {
            std::env::current_exe()?.with_file_name("runtime")
        };
        let dll = dir.join("libvlc.dll");
        let core = dir.join("libvlccore.dll");
        let plugins = dir.join("plugins");
        if !dll.is_file()
            || !core.is_file()
            || !plugins.join("video_output/libvmem_plugin.dll").is_file()
        {
            bail!(
                "{}",
                tr(
                    "The playback runtime is missing. Extract the entire ZIP, including the runtime folder."
                )
            )
        }
        ensure!(
            core.as_os_str().encode_wide().count() < 260,
            "{}",
            tr("Extract the player to a shorter folder path.")
        );
        let indexed = dir.join("runtime.json").is_file()
            && plugins
                .join("plugins.dat")
                .metadata()
                .is_ok_and(|m| m.len() > 100000);
        let path: Vec<u16> = dll.as_os_str().encode_wide().chain([0]).collect();
        unsafe {
            let h = LoadLibraryExW(
                path.as_ptr(),
                ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            );
            let error = tr("Cannot load the x64 playback runtime. Extract the entire ZIP again.");
            ensure!(!h.is_null(), "{error} {}", std::io::Error::last_os_error());
            let module = Module(h);
            let loaded = GetModuleHandleW(w!("libvlccore.dll"));
            ensure!(
                module_path(h)? == dll.canonicalize()?
                    && module_path(loaded)? == core.canonicalize()?,
                "{error}"
            );
            Self::resolve(module, indexed)
        }
    }
    pub fn version(&self) -> String {
        unsafe { string((self.get_version)()) }
    }
    pub fn error(&self) -> String {
        unsafe { string((self.errmsg)()) }
    }
    pub unsafe fn take(&self, p: *mut c_char) -> String {
        unsafe {
            let result = string(p);
            if !p.is_null() {
                (self.free)(p.cast())
            }
            result
        }
    }
}
pub unsafe fn string(p: Text) -> String {
    if p.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
    }
}

pub fn check_output_module(path: &Path) -> Result<()> {
    let output = unsafe { GetModuleHandleW(w!("libvmem_plugin.dll")) };
    ensure!(
        module_path(output)? == path.canonicalize()?,
        "Unexpected video output module."
    );
    Ok(())
}
