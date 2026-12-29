//! Native Direct2D UI over a D3D11 surface.
mod gpu;
mod lens;
mod palette;
mod text;
use crate::{engine::Frame, settings::write_atomic};
use anyhow::{Context, Result, ensure};
use gpu::{FORMAT, Gpu};
pub use lens::{Lens, Motion};
use std::{cell::OnceCell, collections::HashMap, io::Cursor, path::Path, sync::Arc};
use text::Fonts;
use windows::Win32::Graphics::Direct2D::{Common::*, *};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::Interface;
use windows_numerics::{Matrix3x2, Vector2};

#[repr(C)]
#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
impl Rect {
    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
    pub fn cx(self) -> f32 {
        self.x + self.w * 0.5
    }
    pub fn cy(self) -> f32 {
        self.y + self.h * 0.5
    }
    pub fn valid(self) -> bool {
        self.w > 0. && self.h > 0.
    }
    pub fn inside(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    pub fn center(self, w: f32, h: f32) -> Self {
        rect(self.cx() - w * 0.5, self.cy() - h * 0.5, w, h)
    }
    pub fn pad(self, n: f32) -> Self {
        rect(self.x + n, self.y + n, self.w - n * 2., self.h - n * 2.)
    }
    pub fn offset(self, x: f32, y: f32) -> Self {
        rect(self.x + x, self.y + y, self.w, self.h)
    }
    pub fn scale(self, d: f32) -> Self {
        rect(self.x * d, self.y * d, self.w * d, self.h * d)
    }
    pub fn intersect(self, b: Self) -> Self {
        let (x, y) = (self.x.max(b.x), self.y.max(b.y));
        rect(
            x,
            y,
            (self.right().min(b.right()) - x).max(0.),
            (self.bottom().min(b.bottom()) - y).max(0.),
        )
    }
    pub fn union(self, b: Self) -> Self {
        let (x, y) = (self.x.min(b.x), self.y.min(b.y));
        rect(
            x,
            y,
            self.right().max(b.right()) - x,
            self.bottom().max(b.bottom()) - y,
        )
    }
    fn native(self) -> D2D_RECT_F {
        D2D_RECT_F {
            left: self.x,
            top: self.y,
            right: self.right(),
            bottom: self.bottom(),
        }
    }
    fn rounded(self, r: f32) -> D2D1_ROUNDED_RECT {
        D2D1_ROUNDED_RECT {
            rect: self.native(),
            radiusX: r,
            radiusY: r,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Align {
    Left,
    Center,
    Right,
}
use Align::*;
pub type Bitmap = ID2D1Bitmap1;
fn color(rgb: u32, alpha: f32) -> D2D1_COLOR_F {
    let part = |n: u32| ((rgb >> n) & 255) as f32 / 255.;
    D2D1_COLOR_F {
        r: part(16),
        g: part(8),
        b: part(0),
        a: alpha.clamp(0., 1.),
    }
}
fn point(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

type VectorArt = OnceCell<Option<(ID2D1DeviceContext5, ID2D1SvgDocument)>>;

pub struct Renderer {
    gpu: Gpu,
    brush: ID2D1SolidColorBrush,
    fonts: Fonts,
    icons: HashMap<&'static str, Bitmap>,
    artwork: [VectorArt; 2],
    pub text_icon: bool,
    pub dpi: f32,
    pub light: bool,
    pub contrast: bool,
    pub accent: u32,
    pub video: Option<Bitmap>,
    pub frame: Option<Arc<Frame>>,
}
impl Renderer {
    pub fn new(window: Option<usize>, warp: bool) -> Result<Self> {
        let gpu = Gpu::new(window, warp)?;
        let brush = unsafe { gpu.dc.CreateSolidColorBrush(&color(0, 1.), None)? };
        let fonts = Fonts::new()?;
        let mut g = Self {
            gpu,
            brush,
            fonts,
            icons: HashMap::new(),
            artwork: std::array::from_fn(|_| OnceCell::new()),
            text_icon: false,
            dpi: 1.,
            accent: crate::settings::ACCENTS[0],
            light: false,
            contrast: false,
            video: None,
            frame: None,
        };
        let assets: &[(&'static str, &'static [u8])] =
            include!(concat!(env!("OUT_DIR"), "/icons.rs"));
        for &(name, data) in assets {
            g.icons.insert(
                name,
                g.load_icon(data).with_context(|| format!("Icon {name}"))?,
            );
        }
        Ok(g)
    }
    pub fn software(&self) -> bool {
        self.gpu.software
    }
    pub fn area(&self) -> Rect {
        self.gpu.viewport().scale(1. / self.dpi)
    }
    pub fn resize(&mut self, w: u32, h: u32, scale: f32) -> Result<()> {
        self.dpi = scale.max(0.1);
        self.gpu.resize(w, h)
    }
    pub fn begin(&mut self, layered: bool) -> Result<()> {
        self.gpu.begin(layered, self.dpi)
    }
    pub fn overlay(&self) -> Result<()> {
        self.gpu.overlay(self.dpi)
    }
    pub fn compose(&self, lens: Option<Lens>, fade: f32) -> Result<()> {
        let constants = lens.map(|m| m.constants(self.dpi, self.gpu.viewport(), self.accent));
        self.gpu.compose(constants.as_ref(), fade)
    }
    pub fn compose_sidebar(&self, b: Rect, t: f32, power: f32) -> Result<()> {
        let slide = lens::Morph::sidebar(b, self.dpi, self.gpu.viewport(), t, power);
        self.gpu.compose(Some(&slide), 1.)
    }
    pub fn end(&self) -> Result<()> {
        self.gpu.end()
    }
    pub fn present(&self) -> Result<()> {
        self.gpu.present()
    }
    #[cfg(test)]
    pub fn finish_batch(&self) -> Result<()> {
        self.gpu.finish_batch()
    }
    #[cfg(test)]
    pub fn read(&self) -> Result<Vec<u8>> {
        self.gpu.read()
    }
    #[cfg(test)]
    pub fn screenshot(&self, path: &Path) -> Result<()> {
        let bytes = self.read()?;
        encode(
            path,
            &bytes,
            self.gpu.width,
            self.gpu.height,
            self.gpu.width * 4,
            true,
        )
    }
    pub fn snapshot(&self, path: &Path, replace: bool) -> Result<()> {
        let f = self.frame.as_ref().context("No video frame")?;
        if f.surface.is_some() {
            let bytes = self
                .gpu
                .read_video(self.video.as_ref().context("No video texture")?)?;
            return encode(path, &bytes, f.width, f.height, f.width * 4, replace);
        }
        encode(path, f.bytes(), f.width, f.height, f.pitch, replace)
    }
    fn dc(&self) -> &ID2D1DeviceContext {
        &self.gpu.dc
    }
    fn load_icon(&self, bytes: &[u8]) -> Result<Bitmap> {
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info()?;
        let mut raw = vec![0; reader.output_buffer_size().context("PNG size")?];
        let info = reader.next_frame(&mut raw)?;
        let channels = info.color_type.samples();
        let mut out = Vec::with_capacity(info.width as usize * info.height as usize * 4);
        for p in raw[..info.buffer_size()].chunks_exact(channels) {
            let (r, g, b, a) = match p {
                [r, g, b, a] => (*r, *g, *b, *a),
                [r, g, b] => (*r, *g, *b, 255),
                [v, a] => (*v, *v, *v, *a),
                [v] => (*v, *v, *v, 255),
                _ => anyhow::bail!("Unexpected PNG format"),
            };
            let premul = |byte: u8| ((u16::from(byte) * u16::from(a) + 127) / 255) as u8;
            out.extend_from_slice(&[premul(b), premul(g), premul(r), a]);
        }
        self.bitmap(info.width, info.height, info.width * 4, &out, true)
    }
    fn bitmap(&self, w: u32, h: u32, pitch: u32, data: &[u8], alpha: bool) -> Result<Bitmap> {
        ensure!(
            data.len() >= pitch as usize * h as usize && pitch >= 4 * w,
            "Invalid bitmap dimensions"
        );
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: FORMAT,
                alphaMode: if alpha {
                    D2D1_ALPHA_MODE_PREMULTIPLIED
                } else {
                    D2D1_ALPHA_MODE_IGNORE
                },
            },
            dpiX: 96.,
            dpiY: 96.,
            ..Default::default()
        };
        Ok(unsafe {
            self.dc().CreateBitmap(
                D2D_SIZE_U {
                    width: w,
                    height: h,
                },
                Some(data.as_ptr().cast()),
                pitch,
                &props,
            )?
        })
    }
    pub fn frame_bitmap(&self, f: &Frame) -> Result<Bitmap> {
        ensure!(f.surface.is_none(), "Expected a memory frame");
        self.bitmap(f.width, f.height, f.pitch, f.bytes(), false)
    }
    pub fn upload(&mut self, f: Arc<Frame>) -> Result<()> {
        if f.surface.is_some() {
            if self.video.is_none()
                || !self.frame.as_ref().is_some_and(|p| {
                    p.surface.is_some() && p.width == f.width && p.height == f.height
                })
            {
                self.video = Some(self.gpu.video_target(f.width, f.height)?)
            }
            self.gpu
                .copy_video(&f, self.video.as_ref().context("Video surface")?)?;
        } else if let Some(video) = &self.video
            && self.frame.as_ref().is_some_and(|p| p.surface.is_none())
            && let size = unsafe { video.GetPixelSize() }
            && size.width == f.width
            && size.height == f.height
        {
            unsafe {
                video.CopyFromMemory(None, f.bytes().as_ptr().cast(), f.pitch)?;
            }
        } else {
            self.video = Some(self.frame_bitmap(&f)?);
        }
        self.frame = Some(f);
        Ok(())
    }
    pub fn reset_video(&mut self) {
        self.video = None;
        self.frame = None
    }
    pub fn theme(&self, rgb: u32) -> u32 {
        if rgb == self.accent {
            rgb
        } else {
            palette::tone(rgb, self.light, self.contrast)
        }
    }
    pub fn on_accent(&self) -> u32 {
        let c = self.accent;
        let lightness = ((c >> 16) & 255) * 299 + ((c >> 8) & 255) * 587 + (c & 255) * 114;
        if lightness >= 134_000 {
            0x05182f
        } else {
            0xeef8ff
        }
    }
    fn ink(&self, c: u32, a: f32) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&color(self.theme(c), a)) };
        &self.brush
    }
    pub fn clear(&self, c: u32) {
        unsafe { self.dc().Clear(Some(&color(self.theme(c), 1.))) }
    }
    pub fn raw(&self, b: Rect, c: u32, r: f32, a: f32) {
        if !b.valid() || a <= 0. {
            return;
        }
        unsafe {
            self.brush.SetColor(&color(c, a));
            if r > 0. {
                self.dc().FillRoundedRectangle(&b.rounded(r), &self.brush)
            } else {
                self.dc().FillRectangle(&b.native(), &self.brush)
            }
        }
    }
    pub fn clip(&self, b: Rect) {
        unsafe {
            self.dc()
                .PushAxisAlignedClip(&b.native(), D2D1_ANTIALIAS_MODE_ALIASED)
        }
    }
    pub fn unclip(&self) {
        unsafe { self.dc().PopAxisAlignedClip() }
    }
    pub fn fill(&self, b: Rect, c: u32, r: f32, a: f32) {
        self.raw(b, self.theme(c), r, a)
    }
    pub fn stroke(&self, b: Rect, c: u32, r: f32, a: f32) {
        if b.w > 1. && b.h > 1. && a > 0. {
            unsafe {
                self.dc()
                    .DrawRoundedRectangle(&b.pad(0.5).rounded(r), self.ink(c, a), 1., None)
            }
        }
    }
    pub fn line(&self, from: (f32, f32), to: (f32, f32), c: u32, weight: f32, a: f32) {
        unsafe {
            self.dc().DrawLine(
                point(from.0, from.1),
                point(to.0, to.1),
                self.ink(c, a),
                weight,
                None,
            )
        }
    }
    pub fn dot(&self, x: f32, y: f32, r: f32, c: u32, a: f32) {
        if r > 0. {
            unsafe {
                self.dc().FillEllipse(
                    &D2D1_ELLIPSE {
                        point: point(x, y),
                        radiusX: r,
                        radiusY: r,
                    },
                    self.ink(c, a),
                )
            }
        }
    }
    pub fn ring(&self, x: f32, y: f32, r: f32, c: u32, weight: f32, a: f32) {
        if r > 0. {
            unsafe {
                self.dc().DrawEllipse(
                    &D2D1_ELLIPSE {
                        point: point(x, y),
                        radiusX: r,
                        radiusY: r,
                    },
                    self.ink(c, a),
                    weight,
                    None,
                )
            }
        }
    }
    pub fn gradient(&self, b: Rect, top: u32, bottom: u32, r: f32, a: f32, a2: f32) {
        if !b.valid() {
            return;
        }
        unsafe {
            let stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.,
                    color: color(top, a),
                },
                D2D1_GRADIENT_STOP {
                    position: 1.,
                    color: color(bottom, a2),
                },
            ];
            let rt: &ID2D1RenderTarget = self.dc();
            let Ok(stops) =
                rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            else {
                return;
            };
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: point(b.x, b.y),
                endPoint: point(b.x, b.bottom()),
            };
            if let Ok(brush) = rt.CreateLinearGradientBrush(&props, None, &stops) {
                rt.FillRoundedRectangle(&b.rounded(r), &brush)
            }
        }
    }
    pub fn polygon(&self, points: &[(f32, f32)], rgb: u32) {
        if points.len() < 3 {
            return;
        }
        unsafe {
            let Ok(factory) = self.dc().GetFactory() else {
                return;
            };
            let Ok(path) = factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = path.Open() else { return };
            sink.BeginFigure(point(points[0].0, points[0].1), D2D1_FIGURE_BEGIN_FILLED);
            for &(x, y) in &points[1..] {
                sink.AddLine(point(x, y))
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            if sink.Close().is_ok() {
                self.dc().FillGeometry(&path, self.ink(rgb, 1.), None)
            }
        }
    }
    pub fn shadow(&self, b: Rect, r: f32, amount: f32) {
        for i in (1..=14).rev() {
            let d = i as f32 * 1.28;
            self.raw(
                b.pad(-d).offset(0., d * 0.42 + 2.),
                0,
                r + d,
                amount * 0.058 * (1. - i as f32 / 15.) * if self.light { 0.55 } else { 1. },
            )
        }
    }

    pub fn image(&self, img: &Bitmap, b: Rect, a: f32) {
        if b.valid() {
            unsafe {
                self.dc().DrawBitmap(
                    img,
                    Some(&b.native()),
                    a.clamp(0., 1.),
                    D2D1_INTERPOLATION_MODE_LINEAR,
                    None,
                    None,
                )
            }
        }
    }
    pub fn draw_video(&self, area: Rect, b: Rect, angle: i32, flip: i32) {
        let Some(img) = &self.video else { return };
        self.clip(area);
        unsafe {
            let d = self.dpi;
            let (x, y) = (area.cx(), area.cy());
            let (sin, cos) = (angle as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
            let sx = if flip == 1 { -d } else { d };
            let sy = if flip == 2 { -d } else { d };
            let (a, b1, c, d1) = (sx * cos, sx * sin, -sy * sin, sy * cos);
            self.dc().SetTransform(&Matrix3x2 {
                M11: a,
                M12: b1,
                M21: c,
                M22: d1,
                M31: x * d - x * a - y * c,
                M32: y * d - x * b1 - y * d1,
            });
            self.image(img, b, 1.);
            self.dc().SetTransform(&Matrix3x2 {
                M11: d,
                M22: d,
                ..Default::default()
            });
        }
        self.unclip();
    }
    pub fn brand(&self, b: Rect, side: f32) {
        self.brand_variant(b, side, self.text_icon)
    }

    pub fn brand_variant(&self, b: Rect, side: f32, text_only: bool) {
        let px = (side * self.dpi).round().max(1.) as u32;
        let mut dest = b.center(px as f32 / self.dpi, px as f32 / self.dpi);
        dest.x = (dest.x * self.dpi).round() / self.dpi;
        dest.y = (dest.y * self.dpi).round() / self.dpi;
        // Use the same grid-fitted PNGs as Windows at small sizes, then
        // draw the vector paths directly when the graphic is enlarged.
        if px > 64 && self.draw_svg(dest, text_only) {
            return;
        }
        let pair = match px {
            0..=16 => ["player-16", "wordmark-16"],
            17..=20 => ["player-20", "wordmark-20"],
            21..=24 => ["player-24", "wordmark-24"],
            25..=32 => ["player-32", "wordmark-32"],
            33..=40 => ["player-40", "wordmark-40"],
            41..=48 => ["player-48", "wordmark-48"],
            49..=64 => ["player-64", "wordmark-64"],
            65..=96 => ["player-96", "wordmark-96"],
            97..=128 => ["player-128", "wordmark-128"],
            _ => ["player-256", "wordmark-256"],
        };
        self.image(&self.icons[pair[usize::from(text_only)]], dest, 1.);
    }

    fn draw_svg(&self, dest: Rect, text_only: bool) -> bool {
        const SIDE: f32 = 400.;
        let vector = self.artwork[usize::from(text_only)].get_or_init(|| unsafe {
            let context: ID2D1DeviceContext5 = self.dc().cast().ok()?;
            let source: &[u8] = if text_only {
                include_bytes!("../../assets/brand/wordmark.svg")
            } else {
                include_bytes!("../../assets/brand/betterer.svg")
            };
            let stream = SHCreateMemStream(Some(source))?;
            let doc = context
                .CreateSvgDocument(
                    &stream,
                    D2D_SIZE_F {
                        width: SIDE,
                        height: SIDE,
                    },
                )
                .ok()?;
            Some((context, doc))
        });
        let Some((context, doc)) = vector else {
            // Earlier Direct2D versions can still show the largest PNG.
            return false;
        };
        unsafe {
            let mut original = Matrix3x2::default();
            context.GetTransform(&mut original);
            context.SetTransform(&Matrix3x2 {
                M11: dest.w * self.dpi / SIDE,
                M22: dest.h * self.dpi / SIDE,
                M31: dest.x * self.dpi,
                M32: dest.y * self.dpi,
                ..Default::default()
            });
            context.DrawSvgDocument(doc);
            context.SetTransform(&original);
        }
        true
    }

    pub fn icon(&self, key: &str, b: Rect, alpha: f32, zoom: f32, tint: u32) {
        let ink = if tint == 0 { 0x999999 } else { tint };
        if key == "film" {
            return self.glyph(0xe8b2, b, 21. * zoom, ink, alpha);
        }
        let Some(img) = self.icons.get(key) else {
            return;
        };
        unsafe {
            let size = img.GetPixelSize();
            let mut dest = b.center(size.width as f32 * zoom, size.height as f32 * zoom);
            dest.x = (dest.x * self.dpi).round() / self.dpi;
            dest.y = (dest.y * self.dpi).round() / self.dpi;
            self.dc().SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
            self.dc()
                .FillOpacityMask(img, self.ink(ink, alpha), Some(&dest.native()), None);
            self.dc()
                .SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
    }
    pub fn measure(&self, s: &str, size: f32) -> f32 {
        self.fonts.measure(s, size)
    }
    pub fn text(&self, s: &str, b: Rect, size: f32, c: u32, align: Align) {
        self.label(s, b, size, c, align, 400, 1.);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn label(&self, s: &str, b: Rect, size: f32, c: u32, align: Align, weight: i32, a: f32) {
        if !b.valid() || s.is_empty() || a <= 0. {
            return;
        }
        if let Some(layout) = self.fonts.layout(s, b, size, align, weight, false) {
            unsafe {
                self.dc().DrawTextLayout(
                    point(b.x, b.y),
                    &layout,
                    self.ink(c, a),
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                )
            }
        }
    }
    pub fn glyph(&self, code: u32, b: Rect, size: f32, c: u32, a: f32) {
        if let Some(ch) = char::from_u32(code)
            && b.valid()
            && let Some(layout) =
                self.fonts
                    .layout(ch.encode_utf8(&mut [0; 4]), b, size, Center, 400, true)
        {
            unsafe {
                self.dc().DrawTextLayout(
                    point(b.x, b.y),
                    &layout,
                    self.ink(c, a),
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                )
            }
        }
    }
    pub fn check(&self, b: Rect, c: u32, a: f32) {
        let joint = (b.cx() - 1.6, b.cy() + 4.);
        self.line((b.cx() - 5.4, b.cy()), joint, c, 1.7, a);
        self.line(joint, (b.cx() + 6., b.cy() - 4.), c, 1.7, a);
    }
}
fn encode(path: &Path, data: &[u8], w: u32, h: u32, pitch: u32, replace: bool) -> Result<()> {
    let mut rgb = Vec::with_capacity(w as usize * h as usize * 3);
    for row in data.chunks_exact(pitch as usize).take(h as usize) {
        for p in row[..w as usize * 4].as_chunks::<4>().0 {
            rgb.extend_from_slice(&[p[2], p[1], p[0]]);
        }
    }
    let mut buffer = vec![];
    {
        let mut encoder = png::Encoder::new(&mut buffer, w, h);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&rgb)?;
        writer.finish()?;
    }
    write_atomic(path, &buffer, replace)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn brand_geometry_and_transparency() -> Result<()> {
        let _com = crate::engine::Apartment::new();
        let mut g = Renderer::new(None, true)?;
        // Compare small Windows artwork and the large Direct2D drawing.
        for side in [64usize, 256] {
            let w = side as f32;
            g.resize(side as u32, side as u32, 1.)?;
            for text_only in [false, true] {
                g.begin(false)?;
                g.clear(0x112233);
                g.brand_variant(rect(0., 0., w, w), w, text_only);
                g.end()?;
                let data = g.read()?;
                let pixels = data.as_chunks::<4>().0;
                let top = &pixels[side / 10 * side..][..side];
                if text_only {
                    let unchanged = pixels
                        .iter()
                        .filter(|p| p[..3] == [0x33, 0x22, 0x11])
                        .count();
                    assert!(unchanged > pixels.len() / 2 && unchanged < pixels.len() * 9 / 10);
                    assert!(pixels.iter().all(|p| p[0] > p[2]));
                    continue;
                }
                // The sky darkens from left to right, even along a single row.
                assert!(top[side / 8][1] > top[side / 2][1]);
                let mut left = side;
                let mut right = 0;
                let mut above = side;
                for (i, p) in pixels.iter().enumerate() {
                    if p[..3].iter().all(|v| *v > 220) {
                        left = left.min(i % side);
                        right = right.max(i % side);
                        above = above.min(i / side);
                    }
                }
                // Small letters need more clearance than the wide B.
                assert!(left > 0 && side - 1 - right > left && above > left);
            }
        }
        Ok(())
    }

    #[test]
    fn offscreen_shader_and_text() -> Result<()> {
        let _com = crate::engine::Apartment::new();
        let mut g = Renderer::new(None, true)?;
        g.resize(720, 440, 1.25)?;
        assert!(g.measure("Żółć", 15.) > 20.);
        let mut images = vec![];
        for t in [0., 0.38, 0.64, 1.] {
            let from = rect(50., 40., 38., 32.);
            let to = rect(130., 110., 234., 180.);
            g.begin(true)?;
            g.clear(0x101010);
            g.icon("menu", from, 1., 1., 0);
            g.overlay()?;
            g.shadow(to, 16., 1.);
            g.fill(to, g.accent, 16., 1.);
            g.text("Betterer Player", to, 20., 0xffffff, Center);
            g.compose(
                Some(Lens {
                    from,
                    to,
                    radius: 16.,
                    t,
                    power: 1.,
                    home: false,
                }),
                1.,
            )?;
            let frame = g.read()?;
            assert_eq!(frame.len(), 720 * 440 * 4);
            images.push(frame);
        }
        assert!(images.windows(2).all(|p| p[0] != p[1]));
        let i = (160 * 720 + 200) * 4;
        assert_eq!(&images[0][i..i + 3], &g.theme(0x101010).to_le_bytes()[..3]);
        assert_eq!(&images[3][i..i + 3], &g.accent.to_le_bytes()[..3]);
        Ok(())
    }
}
