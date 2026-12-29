//! Direct3D device, flip-model swap chain and ShockGlass composite pass.
use super::{Rect, lens::Morph, rect};
use anyhow::{Context, Result};
use windows::{
    Win32::{
        Foundation::{HMODULE, HWND},
        Graphics::{
            Direct2D::{Common::*, *},
            Direct3D::*,
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
    },
    core::Interface,
};

pub const FORMAT: DXGI_FORMAT = DXGI_FORMAT_B8G8R8A8_UNORM;
struct Surface {
    texture: ID3D11Texture2D,
    bitmap: ID2D1Bitmap1,
    view: ID3D11ShaderResourceView,
}
struct Targets {
    screen: ID3D11Texture2D,
    direct: ID2D1Bitmap1,
    target: ID3D11RenderTargetView,
    layers: Option<[Surface; 2]>,
}
pub struct Gpu {
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    swap: Option<IDXGISwapChain1>,
    targets: Option<Targets>,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    sampler: ID3D11SamplerState,
    view: ID3D11Buffer,
    params: ID3D11Buffer,
    pub dc: ID2D1DeviceContext,
    pub width: u32,
    pub height: u32,
    pub software: bool,
}

fn pixel_format() -> D2D1_PIXEL_FORMAT {
    D2D1_PIXEL_FORMAT {
        format: FORMAT,
        alphaMode: D2D1_ALPHA_MODE_IGNORE,
    }
}
fn texture(device: &ID3D11Device, desc: &D3D11_TEXTURE2D_DESC) -> Result<ID3D11Texture2D> {
    let mut result = None;
    unsafe { device.CreateTexture2D(desc, None, Some(&mut result))? }
    result.context("Texture allocation failed")
}
impl Gpu {
    pub fn new(window: Option<usize>, warp: bool) -> Result<Self> {
        unsafe {
            let create = |driver| -> Result<_> {
                let mut device = None;
                let mut ctx = None;
                D3D11CreateDevice(
                    None,
                    driver,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    Some(&[D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0]),
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    None,
                    Some(&mut ctx),
                )?;
                Ok((
                    device.context("D3D11 device")?,
                    ctx.context("D3D11 context")?,
                ))
            };
            let (device, ctx, software) =
                if !warp && let Ok((d, c)) = create(D3D_DRIVER_TYPE_HARDWARE) {
                    (d, c, false)
                } else {
                    let (d, c) = create(D3D_DRIVER_TYPE_WARP)?;
                    (d, c, true)
                };
            let dx: IDXGIDevice1 = device.cast()?;
            dx.SetMaximumFrameLatency(1)?;
            let swap = if let Some(h) = window {
                let hwnd = HWND(h as _);
                let factory: IDXGIFactory2 = dx.GetAdapter()?.GetParent()?;
                let desc = DXGI_SWAP_CHAIN_DESC1 {
                    Width: 1,
                    Height: 1,
                    Format: FORMAT,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                    BufferCount: 2,
                    SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                    Scaling: DXGI_SCALING_STRETCH,
                    AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                    ..Default::default()
                };
                let swap = factory.CreateSwapChainForHwnd(&device, hwnd, &desc, None, None)?;
                factory.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER)?;
                Some(swap)
            } else {
                None
            };
            let factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dc = factory
                .CreateDevice(&dx)?
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let mut vs = None;
            let mut ps = None;
            let mut sampler = None;
            device.CreateVertexShader(
                include_bytes!(concat!(env!("OUT_DIR"), "/vs.cso")),
                None,
                Some(&mut vs),
            )?;
            device.CreatePixelShader(
                include_bytes!(concat!(env!("OUT_DIR"), "/ps.cso")),
                None,
                Some(&mut ps),
            )?;
            let address = D3D11_TEXTURE_ADDRESS_CLAMP;
            device.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: address,
                    AddressV: address,
                    AddressW: address,
                    MaxLOD: f32::MAX,
                    ComparisonFunc: D3D11_COMPARISON_NEVER,
                    ..Default::default()
                },
                Some(&mut sampler),
            )?;
            let buffer = |size| -> Result<ID3D11Buffer> {
                let mut out = None;
                device.CreateBuffer(
                    &D3D11_BUFFER_DESC {
                        ByteWidth: size,
                        BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                        ..Default::default()
                    },
                    None,
                    Some(&mut out),
                )?;
                out.context("ShockGlass constant buffer")
            };
            let view = buffer(16)?;
            let params = buffer(std::mem::size_of::<Morph>() as u32)?;
            Ok(Self {
                device,
                ctx,
                swap,
                targets: None,
                vs: vs.context("Vertex shader")?,
                ps: ps.context("Pixel shader")?,
                sampler: sampler.context("Sampler")?,
                view,
                params,
                dc,
                width: 0,
                height: 0,
                software,
            })
        }
    }
    pub fn viewport(&self) -> Rect {
        rect(0., 0., self.width as f32, self.height as f32)
    }
    fn desc(&self) -> D3D11_TEXTURE2D_DESC {
        D3D11_TEXTURE2D_DESC {
            Width: self.width,
            Height: self.height,
            Format: FORMAT,
            MipLevels: 1,
            ArraySize: 1,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
            ..Default::default()
        }
    }
    fn bitmap(&self, texture: &ID3D11Texture2D, direct: bool) -> Result<ID2D1Bitmap1> {
        let surface: IDXGISurface = texture.cast()?;
        let mut flags = D2D1_BITMAP_OPTIONS_TARGET;
        if direct {
            flags |= D2D1_BITMAP_OPTIONS_CANNOT_DRAW;
        }
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: pixel_format(),
            dpiX: 96.,
            dpiY: 96.,
            bitmapOptions: flags,
            ..Default::default()
        };
        Ok(unsafe {
            self.dc
                .CreateBitmapFromDxgiSurface(&surface, Some(&props))?
        })
    }
    pub fn video_target(&self, w: u32, h: u32) -> Result<ID2D1Bitmap1> {
        let target = texture(
            &self.device,
            &D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                ..self.desc()
            },
        )?;
        self.bitmap(&target, false)
    }
    pub fn copy_video(&self, frame: &crate::engine::Frame, bitmap: &ID2D1Bitmap1) -> Result<()> {
        let target: ID3D11Texture2D = unsafe { bitmap.GetSurface()? }.cast()?;
        frame
            .surface
            .as_ref()
            .context("No shared video surface")?
            .copy_to(&self.device, &self.ctx, &target)?;
        Ok(())
    }
    pub fn read_video(&self, bitmap: &ID2D1Bitmap1) -> Result<Vec<u8>> {
        let texture: ID3D11Texture2D = unsafe { bitmap.GetSurface()? }.cast()?;
        let size = unsafe { bitmap.GetPixelSize() };
        self.read_texture(&texture, size.width, size.height)
    }
    fn layer(&self) -> Result<Surface> {
        let texture = texture(&self.device, &self.desc())?;
        let mut view = None;
        unsafe {
            self.device
                .CreateShaderResourceView(&texture, None, Some(&mut view))?
        }
        let bitmap = self.bitmap(&texture, false)?;
        Ok(Surface {
            texture,
            bitmap,
            view: view.context("Transition texture")?,
        })
    }
    pub fn resize(&mut self, w: u32, h: u32) -> Result<()> {
        if w == 0 || h == 0 || self.targets.is_some() && w == self.width && h == self.height {
            return Ok(());
        }
        unsafe {
            self.dc.SetTarget(None);
            self.ctx.ClearState();
            self.targets = None;
            self.width = w;
            self.height = h;
            let screen = if let Some(swap) = &self.swap {
                swap.ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
                swap.GetBuffer::<ID3D11Texture2D>(0)?
            } else {
                texture(&self.device, &self.desc())?
            };
            let direct = self.bitmap(&screen, true)?;
            let mut target = None;
            self.device
                .CreateRenderTargetView(&screen, None, Some(&mut target))?;
            self.targets = Some(Targets {
                screen,
                direct,
                target: target.context("Render target view")?,
                layers: None,
            });
            self.ctx.UpdateSubresource(
                &self.view,
                0,
                None,
                [w as f32, h as f32, 0., 0.].as_ptr().cast(),
                0,
                0,
            );
        }
        Ok(())
    }
    fn targets(&self) -> &Targets {
        self.targets.as_ref().expect("resize before drawing")
    }
    fn layers(&self) -> &[Surface; 2] {
        self.targets()
            .layers
            .as_ref()
            .expect("begin layered frame first")
    }
    pub fn begin(&mut self, layered: bool, dpi: f32) -> Result<()> {
        if layered && self.targets().layers.is_none() {
            let layers = [self.layer()?, self.layer()?];
            self.targets.as_mut().unwrap().layers = Some(layers);
        }
        let target = if layered {
            &self.layers()[0].bitmap
        } else {
            &self.targets().direct
        };
        self.start(target, dpi);
        Ok(())
    }
    fn start(&self, target: &ID2D1Bitmap1, dpi: f32) {
        unsafe {
            self.dc.SetTarget(target);
            self.dc.BeginDraw();
            self.dc.SetTransform(&windows_numerics::Matrix3x2 {
                M11: dpi,
                M22: dpi,
                ..Default::default()
            });
        }
    }
    pub fn end(&self) -> Result<()> {
        unsafe {
            let result = self.dc.EndDraw(None, None);
            self.dc.SetTarget(None);
            result?;
        }
        Ok(())
    }
    pub fn overlay(&self, dpi: f32) -> Result<()> {
        self.end()?;
        let [base, over] = self.layers();
        unsafe { self.ctx.CopyResource(&over.texture, &base.texture) }
        self.start(&over.bitmap, dpi);
        Ok(())
    }
    pub fn compose(&self, morph: Option<&Morph>, fade: f32) -> Result<()> {
        self.end()?;
        let [base, over] = self.layers();
        let targets = self.targets();
        let ctx = &self.ctx;
        unsafe {
            if morph.is_none() && fade < 1. {
                self.start(&base.bitmap, 1.);
                self.dc.DrawBitmap(
                    &over.bitmap,
                    None,
                    fade.clamp(0., 1.),
                    D2D1_INTERPOLATION_MODE_LINEAR,
                    None,
                    None,
                );
                self.end()?;
            }
            ctx.CopyResource(
                &targets.screen,
                if morph.is_none() && fade >= 1. {
                    &over.texture
                } else {
                    &base.texture
                },
            );
            let Some(m) = morph else { return Ok(()) };
            ctx.UpdateSubresource(&self.params, 0, None, std::ptr::from_ref(m).cast(), 0, 0);
            let viewport = D3D11_VIEWPORT {
                Width: self.width as f32,
                Height: self.height as f32,
                MaxDepth: 1.,
                ..Default::default()
            };
            ctx.RSSetViewports(Some(&[viewport]));
            ctx.OMSetRenderTargets(Some(&[Some(targets.target.clone())]), None);
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            ctx.IASetInputLayout(None);
            ctx.VSSetShader(&self.vs, None);
            ctx.PSSetShader(&self.ps, None);
            ctx.VSSetConstantBuffers(0, Some(&[Some(self.view.clone())]));
            ctx.VSSetConstantBuffers(2, Some(&[Some(self.params.clone())]));
            ctx.PSSetConstantBuffers(2, Some(&[Some(self.params.clone())]));
            ctx.PSSetShaderResources(6, Some(&[Some(base.view.clone()), Some(over.view.clone())]));
            ctx.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            ctx.Draw(4, 0);
            ctx.PSSetShaderResources(6, Some(&[None, None]));
            ctx.OMSetRenderTargets(None, None);
        }
        Ok(())
    }
    pub fn present(&self) -> Result<()> {
        if let Some(swap) = &self.swap {
            unsafe { swap.Present(1, DXGI_PRESENT(0)).ok()? }
        }
        Ok(())
    }
    // Wait for just this command stream, without a desktop refresh or an
    // expensive readback of every pixel. Only used for offscreen timings.
    #[cfg(test)]
    pub fn finish_batch(&self) -> Result<()> {
        let mut query = None;
        let desc = D3D11_QUERY_DESC {
            Query: D3D11_QUERY_EVENT,
            MiscFlags: 0,
        };
        unsafe {
            self.device.CreateQuery(&desc, Some(&mut query))?;
            let query = query.context("GPU timestamp query")?;
            self.ctx.End(&query);
            self.ctx.Flush();
            let start = std::time::Instant::now();
            let mut ready = 0i32;
            while ready == 0 {
                self.ctx.GetData(
                    &query,
                    Some(std::ptr::from_mut(&mut ready).cast()),
                    4,
                    D3D11_ASYNC_GETDATA_DONOTFLUSH.0 as u32,
                )?;
                if start.elapsed().as_secs() >= 5 {
                    anyhow::bail!("GPU sync timeout")
                }
                if ready == 0 {
                    std::thread::yield_now()
                }
            }
        }
        Ok(())
    }
    #[cfg(test)]
    pub fn read(&self) -> Result<Vec<u8>> {
        self.read_texture(&self.targets().screen, self.width, self.height)
    }
    fn read_texture(&self, source: &ID3D11Texture2D, w: u32, h: u32) -> Result<Vec<u8>> {
        let d = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..self.desc()
        };
        let copy = texture(&self.device, &d)?;
        let mut pixels = vec![0; w as usize * h as usize * 4];
        unsafe {
            self.ctx.CopyResource(&copy, source);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            for (y, row) in pixels.chunks_exact_mut(w as usize * 4).enumerate() {
                let src = map.pData.cast::<u8>().add(y * map.RowPitch as usize);
                std::ptr::copy_nonoverlapping(src, row.as_mut_ptr(), row.len());
            }
            self.ctx.Unmap(&copy, 0);
        }
        Ok(pixels)
    }
}
