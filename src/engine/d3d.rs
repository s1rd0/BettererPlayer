//! Offscreen output for the Direct3D 11 plug-in shipped with VLC 3.0.24.
//! Its external swap-chain path asks for the viewport via two GUIDs, draws
//! video and subpictures into buffer 0, and calls Present1 on the vout thread.
//! Keep the decoder's context separate from the UI's Direct2D pipeline.
#![allow(non_snake_case)]
use super::{Frame, Output};
use std::{
    ffi::c_void,
    sync::{Arc, Mutex, OnceLock, atomic::Ordering},
};
use windows::{
    Win32::{
        Foundation::{E_FAIL, E_INVALIDARG, E_NOTIMPL, HMODULE, HWND, S_OK},
        Graphics::{
            Direct3D::*,
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
    },
    core::{BOOL, GUID, HRESULT, IUnknown, Interface, OutRef, Ref, Result, implement},
};

const WIDTH: GUID = GUID::from_u128(0xf1b59347_1643_411a_ad6b_c780177a06b6);
const HEIGHT: GUID = GUID::from_u128(0x6ea976a0_9d60_4bb7_a5a9_7dd1187fc9bd);

fn texture(device: &ID3D11Device, w: u32, h: u32, shared: bool) -> Result<ID3D11Texture2D> {
    let d = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        MipLevels: 1,
        ArraySize: 1,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
        MiscFlags: if shared {
            D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX.0 as u32
        } else {
            0
        },
        ..Default::default()
    };
    let mut t = None;
    unsafe {
        device.CreateTexture2D(&d, None, Some(&mut t))?;
    }
    t.ok_or_else(|| E_FAIL.into())
}

struct View {
    texture: ID3D11Texture2D,
    key: IDXGIKeyedMutex,
}
impl View {
    fn new(texture: ID3D11Texture2D) -> Result<Self> {
        let key = texture.cast()?;
        Ok(Self { texture, key })
    }
    // A published slot is immutable until both the UI and mailbox let go.
    // Key zero serializes the GPU copies even after the CPU references drop.
    fn copy(
        &self,
        ctx: &ID3D11DeviceContext,
        to: &ID3D11Texture2D,
        from: &ID3D11Texture2D,
    ) -> Result<()> {
        unsafe {
            // WAIT_TIMEOUT and WAIT_ABANDONED are positive HRESULTs.
            if (self.key.vtable().AcquireSync)(self.key.as_raw(), 0, 50) != S_OK {
                return Err(E_FAIL.into());
            }
            ctx.CopyResource(to, from);
            ctx.Flush();
            self.key.ReleaseSync(0)
        }
    }
}

pub struct Surface {
    decoder: View,
    display: OnceLock<View>,
}
impl Surface {
    pub fn copy_to(
        &self,
        device: &ID3D11Device,
        ctx: &ID3D11DeviceContext,
        target: &ID3D11Texture2D,
    ) -> Result<()> {
        if self.display.get().is_none() {
            // The original texture owns this legacy DXGI shared handle.
            let resource: IDXGIResource = self.decoder.texture.cast()?;
            let mut opened = None;
            unsafe {
                device.OpenSharedResource(resource.GetSharedHandle()?, &mut opened)?;
            }
            let _ = self.display.set(View::new(opened.ok_or(E_FAIL)?)?);
        }
        let view = self.display.get().ok_or(E_FAIL)?;
        view.copy(ctx, target, &view.texture)
    }
}

pub(super) struct VideoOutput {
    chain: IDXGISwapChain1,
    context: ID3D11DeviceContext,
}
impl VideoOutput {
    pub fn new(mail: Arc<Output>, w: u32, h: u32) -> Result<Self> {
        let (mut device, mut ctx) = (None, None);
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut ctx),
            )?;
        }
        let device = device.ok_or(E_FAIL)?;
        let context = ctx.ok_or(E_FAIL)?;
        let back = texture(&device, w, h, false)?;
        let mut slots = Vec::with_capacity(3);
        for _ in 0..3 {
            let surface = Surface {
                decoder: View::new(texture(&device, w, h, true)?)?,
                display: OnceLock::new(),
            };
            slots.push(Arc::new(Frame::shared(w, h, surface)));
        }
        let chain = VideoChain {
            w,
            h,
            mail,
            back,
            ctx: context.clone(),
            slots: Mutex::new(slots),
        }
        .into();
        Ok(Self { chain, context })
    }
    pub fn options(&self) -> [String; 3] {
        // These are process-local COM references, never paths or user options.
        // Player owns both through media_player_stop and media_player_release.
        [
            format!("winrt-d3dcontext={}", self.context.as_raw() as usize),
            format!("winrt-swapchain={}", self.chain.as_raw() as usize),
            "vout=direct3d11,none".into(),
        ]
    }
}
#[implement(IDXGISwapChain1)]
struct VideoChain {
    w: u32,
    h: u32,
    mail: Arc<Output>,
    back: ID3D11Texture2D,
    ctx: ID3D11DeviceContext,
    slots: Mutex<Vec<Arc<Frame>>>,
}
impl VideoChain_Impl {
    fn submit(&self) -> HRESULT {
        let slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        let Some(f) = slots.iter().find(|f| Arc::strong_count(f) == 1) else {
            return S_OK;
        };
        let Some(surface) = &f.surface else {
            return E_FAIL;
        };
        let dst = &surface.decoder;
        if let Err(e) = dst.copy(&self.ctx, &dst.texture, &self.back) {
            self.mail.failed.store(true, Ordering::Release);
            return e.code();
        }
        self.mail.publish(f.clone());
        S_OK
    }
}

// Implement the narrow surface contract used by this version of VideoLAN's
// plug-in. There is no separate window, fullscreen state or monitor.
impl IDXGIObject_Impl for VideoChain_Impl {
    fn SetPrivateData(&self, _: *const GUID, _: u32, _: *const c_void) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn SetPrivateDataInterface(&self, _: *const GUID, _: Ref<IUnknown>) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetPrivateData(
        &self,
        name: *const GUID,
        pdatasize: *mut u32,
        pdata: *mut c_void,
    ) -> Result<()> {
        if name.is_null() || pdatasize.is_null() {
            return Err(E_INVALIDARG.into());
        }
        unsafe {
            let value = if *name == WIDTH {
                self.w
            } else if *name == HEIGHT {
                self.h
            } else {
                return Err(DXGI_ERROR_NOT_FOUND.into());
            };
            let size = *pdatasize;
            *pdatasize = 4;
            if !pdata.is_null() {
                if size < 4 {
                    return Err(DXGI_ERROR_MORE_DATA.into());
                }
                pdata.cast::<u32>().write_unaligned(value);
            }
        }
        Ok(())
    }
    fn GetParent(&self, _: *const GUID, _: *mut *mut c_void) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}
impl IDXGIDeviceSubObject_Impl for VideoChain_Impl {
    fn GetDevice(&self, riid: *const GUID, ppdevice: *mut *mut c_void) -> Result<()> {
        if riid.is_null() || ppdevice.is_null() {
            return Err(E_INVALIDARG.into());
        }
        unsafe { self.ctx.GetDevice()?.query(riid, ppdevice).ok() }
    }
}
impl IDXGISwapChain_Impl for VideoChain_Impl {
    fn Present(&self, _: u32, _: DXGI_PRESENT) -> HRESULT {
        self.submit()
    }
    fn GetBuffer(&self, buffer: u32, riid: *const GUID, ppsurface: *mut *mut c_void) -> Result<()> {
        if buffer != 0 || riid.is_null() || ppsurface.is_null() {
            return Err(E_INVALIDARG.into());
        }
        unsafe { self.back.query(riid, ppsurface).ok() }
    }
    fn SetFullscreenState(&self, _: BOOL, _: Ref<IDXGIOutput>) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetFullscreenState(&self, _: *mut BOOL, _: OutRef<IDXGIOutput>) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetDesc(&self) -> Result<DXGI_SWAP_CHAIN_DESC> {
        Err(E_NOTIMPL.into())
    }
    fn ResizeBuffers(
        &self,
        _: u32,
        width: u32,
        height: u32,
        _: DXGI_FORMAT,
        _: &DXGI_SWAP_CHAIN_FLAG,
    ) -> Result<()> {
        if width == self.w && height == self.h {
            Ok(())
        } else {
            Err(E_INVALIDARG.into())
        }
    }
    fn ResizeTarget(&self, _: *const DXGI_MODE_DESC) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetContainingOutput(&self) -> Result<IDXGIOutput> {
        Err(E_NOTIMPL.into())
    }
    fn GetFrameStatistics(&self, _: *mut DXGI_FRAME_STATISTICS) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetLastPresentCount(&self) -> Result<u32> {
        Ok(self.mail.produced() as u32)
    }
}
impl IDXGISwapChain1_Impl for VideoChain_Impl {
    fn GetDesc1(&self) -> Result<DXGI_SWAP_CHAIN_DESC1> {
        Err(E_NOTIMPL.into())
    }
    fn GetFullscreenDesc(&self) -> Result<DXGI_SWAP_CHAIN_FULLSCREEN_DESC> {
        Err(E_NOTIMPL.into())
    }
    fn GetHwnd(&self) -> Result<HWND> {
        Err(E_NOTIMPL.into())
    }
    fn GetCoreWindow(&self, _: *const GUID, _: *mut *mut c_void) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn Present1(&self, _: u32, _: DXGI_PRESENT, _: *const DXGI_PRESENT_PARAMETERS) -> HRESULT {
        self.submit()
    }
    fn IsTemporaryMonoSupported(&self) -> BOOL {
        false.into()
    }
    fn GetRestrictToOutput(&self) -> Result<IDXGIOutput> {
        Err(E_NOTIMPL.into())
    }
    fn SetBackgroundColor(&self, _: *const DXGI_RGBA) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetBackgroundColor(&self) -> Result<DXGI_RGBA> {
        Err(E_NOTIMPL.into())
    }
    fn SetRotation(&self, _: DXGI_MODE_ROTATION) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetRotation(&self) -> Result<DXGI_MODE_ROTATION> {
        Err(E_NOTIMPL.into())
    }
}
