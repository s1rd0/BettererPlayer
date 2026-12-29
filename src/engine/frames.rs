//! Newest-frame mailbox for the GPU and compatibility video outputs.
//! The renderer never needs to hold a mutex while uploading a texture.
use super::api::Handle;
use std::{
    ffi::c_char,
    ptr,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    time::Instant,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const FRAME_READY: u32 = WM_APP + 22;
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub pitch: u32,
    offset: usize,
    storage: Vec<u8>,
    pub surface: Option<super::d3d::Surface>,
}
impl Frame {
    fn new(width: u32, height: u32) -> Option<Self> {
        if width == 0
            || height == 0
            || width > 16384
            || height > 16384
            || u64::from(width) * u64::from(height) > 34_000_000
        {
            return None;
        }
        let pitch = (width * 4 + 63) & !63;
        let size = pitch as usize * ((height + 31) & !31) as usize + 63;
        let mut storage = Vec::<u8>::new();
        storage.try_reserve_exact(size).ok()?;
        storage.resize(size, 0);
        let offset = storage.as_ptr().align_offset(64);
        Some(Self {
            width,
            height,
            pitch,
            offset,
            storage,
            surface: None,
        })
    }
    pub(super) fn shared(width: u32, height: u32, surface: super::d3d::Surface) -> Self {
        Self {
            width,
            height,
            pitch: 0,
            offset: 0,
            storage: vec![],
            surface: Some(surface),
        }
    }
    pub fn bytes(&self) -> &[u8] {
        &self.storage[self.offset..self.offset + (self.pitch * self.height) as usize]
    }
}
#[derive(Default)]
pub struct Output {
    pub first: OnceLock<Instant>,
    pub failed: std::sync::atomic::AtomicBool,
    pub direct: std::sync::atomic::AtomicBool,
    pub count: AtomicU64,
    pub window: AtomicUsize,
    pub thumbnail: Option<u32>,
    latest: Mutex<Option<Arc<Frame>>>,
}
impl Output {
    pub fn consume(&self) -> Option<Arc<Frame>> {
        self.latest.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
    pub(super) fn publish(&self, frame: Arc<Frame>) {
        self.first.get_or_init(Instant::now);
        let wake = self
            .latest
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .replace(frame)
            .is_none();
        self.count.fetch_add(1, Ordering::Release);
        let hwnd = self.window.load(Ordering::Relaxed);
        if wake && hwnd != 0 {
            unsafe {
                PostMessageW(hwnd as _, FRAME_READY, 0, 0);
            }
        }
    }
    pub fn direct(&self) -> bool {
        self.direct.load(Ordering::Acquire)
    }
    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }
    pub fn produced(&self) -> u64 {
        self.count.load(Ordering::Acquire)
    }
}
struct Stream {
    output: *const Output,
    slots: [Arc<Frame>; 3],
}

// SAFETY: libVLC calls setup with the stable Output address passed to
// video_set_callbacks. Session::drop stops and joins the vout before dropping
// its Arc<Output>. Each successful setup has its own cleanup and frame pool.
pub unsafe extern "C" fn setup(
    opaque: *mut Handle,
    chroma: *mut c_char,
    w: *mut u32,
    h: *mut u32,
    pitch: *mut u32,
    lines: *mut u32,
) -> u32 {
    unsafe {
        let output = (*opaque).cast::<Output>();
        if *w == 0 || *h == 0 {
            return 0;
        }
        if let Some(height) = (*output).thumbnail {
            *h = height;
            *w = 320;
        }
        let alloc = || Frame::new(*w, *h).map(Arc::new);
        let (Some(a), Some(b), Some(c)) = (alloc(), alloc(), alloc()) else {
            return 0;
        };
        ptr::copy_nonoverlapping(b"RV32".as_ptr(), chroma.cast(), 4);
        *pitch = a.pitch;
        *lines = (*h + 31) & !31;
        *opaque = Box::into_raw(Box::new(Stream {
            output,
            slots: [a, b, c],
        }))
        .cast();
        3
    }
}
pub unsafe extern "C" fn clean(opaque: Handle) {
    unsafe {
        drop(Box::from_raw(opaque.cast::<Stream>()));
    }
}
// vmem serializes lock, fill and display per Stream. A slot is writable only
// after the UI and mailbox have both released their references to its pixels.
pub unsafe extern "C" fn lock(opaque: Handle, planes: *mut Handle) -> Handle {
    unsafe {
        let bank = &mut (*opaque.cast::<Stream>()).slots;
        let slot = if let Some(index) = bank.iter().position(|f| Arc::strong_count(f) == 1) {
            &mut bank[index]
        } else {
            // A snapshot can retain an extra frame beyond one presentation.
            let (w, h) = (bank[0].width, bank[0].height);
            let Some(new) = Frame::new(w, h) else {
                *planes = ptr::null_mut();
                return ptr::null_mut();
            };
            bank[0] = Arc::new(new);
            &mut bank[0]
        };
        let Some(frame) = Arc::get_mut(slot) else {
            *planes = ptr::null_mut();
            return ptr::null_mut();
        };
        *planes = frame.storage.as_mut_ptr().add(frame.offset).cast();
        ptr::from_mut(slot).cast()
    }
}
pub unsafe extern "C" fn display(opaque: Handle, picture: Handle) {
    if !picture.is_null() {
        unsafe {
            let out = &*(*opaque.cast::<Stream>()).output;
            out.publish((*picture.cast::<Arc<Frame>>()).clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_ownership_survives_reconfiguration() {
        let output = Output::default();
        let mut opaque = ptr::from_ref(&output).cast_mut().cast();
        let (mut w, mut h, mut pitch, mut lines) = (127, 67, 0, 0);
        let mut chroma = [0; 4];
        let mut retained = vec![];
        unsafe {
            assert_eq!(
                setup(
                    &mut opaque,
                    chroma.as_mut_ptr(),
                    &mut w,
                    &mut h,
                    &mut pitch,
                    &mut lines
                ),
                3
            );
            assert_eq!(pitch, 512);
            assert_eq!(lines, 96);
            for b in 0..6u8 {
                let mut plane = ptr::null_mut();
                let picture = lock(opaque, &mut plane);
                assert_eq!(plane.addr() % 64, 0);
                *plane.cast::<u8>() = b;
                display(opaque, picture);
                retained.push(output.consume().unwrap());
            }
            clean(opaque);
        }
        for (i, f) in retained.iter().enumerate() {
            assert_eq!(f.bytes()[0], i as u8)
        }
        assert!(Frame::new(u32::MAX, 123).is_none());
    }
}
