//! Direct2D / DirectWrite drawing layer shared by the interface and the print renderer.
use crate::gfx::{alpha, r, sct, Al, Mx, Pix, ID, R};
use crate::themes::FONTS;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Imaging::*;

pub type Bmp = ID2D1Bitmap;
pub type Lay = IDWriteTextLayout;
pub fn bsize(b: &Bmp) -> (f32, f32) { let s = unsafe { b.GetSize() }; (s.width, s.height) }
fn d2(q: R) -> D2D_RECT_F { D2D_RECT_F { left: q.x, top: q.y, right: q.right(), bottom: q.bottom() } }
fn m3(m: &Mx) -> Matrix3x2 { Matrix3x2 { M11: m.a, M12: m.b, M21: m.c, M22: m.d, M31: m.e, M32: m.f } }
pub fn cf(c: u32) -> D2D1_COLOR_F { D2D1_COLOR_F { a: (c >> 24) as f32 / 255., r: ((c >> 16) & 255) as f32 / 255., g: ((c >> 8) & 255) as f32 / 255., b: (c & 255) as f32 / 255. } }
fn pt(x: f32, y: f32) -> D2D_POINT_2F { D2D_POINT_2F { x, y } }

#[implement(IDWriteFontCollectionLoader)]
struct FontLoader(Vec<PathBuf>);
#[implement(IDWriteFontFileEnumerator)]
struct FontEnum(Vec<PathBuf>, IDWriteFactory, std::cell::Cell<isize>);
impl IDWriteFontCollectionLoader_Impl for FontLoader_Impl {
    fn CreateEnumeratorFromKey(&self, f: Option<&IDWriteFactory>, _: *const core::ffi::c_void, _: u32) -> Result<IDWriteFontFileEnumerator> { Ok(FontEnum(self.0.clone(), f.ok_or(E_INVALIDARG)?.clone(), std::cell::Cell::new(-1)).into()) }
}
impl IDWriteFontFileEnumerator_Impl for FontEnum_Impl {
    fn MoveNext(&self) -> Result<BOOL> { self.2.set(self.2.get() + 1); Ok(((self.2.get() as usize) < self.0.len()).into()) }
    fn GetCurrentFontFile(&self) -> Result<IDWriteFontFile> { let p = HSTRING::from(self.0[self.2.get() as usize].as_os_str()); unsafe { self.1.CreateFontFileReference(&p, None) } }
}
pub fn d2d() -> Result<ID2D1Factory> { unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None) } }

type Glyph = (Option<ID2D1PathGeometry>, Option<ID2D1PathGeometry>, Option<ID2D1PathGeometry>);
pub struct Gfx { pub f: ID2D1Factory, pub dw: IDWriteFactory, fonts: Option<IDWriteFontCollection>, _loader: Option<IDWriteFontCollectionLoader>, pub rt: ID2D1RenderTarget, br: ID2D1SolidColorBrush, shadow: Option<ID2D1Bitmap>, fmts: HashMap<(u8, u32, bool, u8, bool), IDWriteTextFormat>, icons: HashMap<&'static str, Glyph>, decor: HashMap<String, Glyph>, pub m: Mx, decor_src: std::sync::Arc<HashMap<String, [String; 3]>>, icon_src: String, wic: Option<(IWICBitmap, u32, u32)> }

fn bez(s: &ID2D1GeometrySink, a: D2D_POINT_2F, b: D2D_POINT_2F, c: D2D_POINT_2F) { unsafe { s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: a, point2: b, point3: c }) } }
impl Gfx {
    pub fn new(f: ID2D1Factory, rt: ID2D1RenderTarget, assets: &Path, decor_src: std::sync::Arc<HashMap<String, [String; 3]>>) -> Result<Gfx> { unsafe {
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED)?;
        let mut files: Vec<PathBuf> = std::fs::read_dir(assets.join("fonts")).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ttf"))).collect()).unwrap_or_default(); files.sort();
        let ld: IDWriteFontCollectionLoader = FontLoader(files).into();
        let fonts = dw.RegisterFontCollectionLoader(&ld).and_then(|_| { let k = 1u32; dw.CreateCustomFontCollection(&ld, &k as *const _ as *const _, 4) }).ok();
        let br = rt.CreateSolidColorBrush(&cf(!0), None)?; rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let mut g = Gfx { f, dw, fonts, _loader: Some(ld), rt, br, shadow: None, fmts: HashMap::new(), icons: HashMap::new(), decor: HashMap::new(), m: ID, decor_src, icon_src: std::fs::read_to_string(assets.join("icons.txt")).unwrap_or_default(), wic: None };
        g.make_shadow(); Ok(g)
    } }
    /// A picture in memory instead of the screen, for printing.
    pub fn offscreen(w: u32, h: u32, assets: &Path, decor: std::sync::Arc<HashMap<String, [String; 3]>>) -> std::result::Result<Gfx, String> { unsafe { let mk = || -> Result<Gfx> {
        let f = super::load::wic()?; let bmp = f.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?; let d = d2d()?;
        let rt = d.CreateWicBitmapRenderTarget(&bmp, &D2D1_RENDER_TARGET_PROPERTIES { r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT, pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96., dpiY: 96., usage: D2D1_RENDER_TARGET_USAGE_NONE, minLevel: D2D1_FEATURE_LEVEL_DEFAULT })?;
        let mut g = Gfx::new(d, rt, assets, decor.clone())?; g.wic = Some((bmp, w, h)); g.rt.BeginDraw(); g.rt.Clear(Some(&cf(0xffffffff))); Ok(g) }; mk().map_err(|e| e.message()) } }
    pub fn finish(self) -> std::result::Result<Pix, String> { unsafe { let f = || -> Result<Pix> { self.rt.EndDraw(None, None)?; let (b, w, h) = self.wic.as_ref().unwrap(); let mut d = vec![0u8; *w as usize * *h as usize * 4]; b.CopyPixels(std::ptr::null(), w * 4, &mut d)?; Ok(Pix { w: *w, h: *h, d }) }; f().map_err(|e| e.message()) } }
    /// Switches to a new target after the old one was lost.
    pub fn retarget(&mut self, rt: ID2D1RenderTarget) -> Result<()> { unsafe { self.br = rt.CreateSolidColorBrush(&cf(!0), None)?; rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE); } self.rt = rt; self.make_shadow(); Ok(()) }
    fn make_shadow(&mut self) { // 64px tile: a 32px box blurred with a 16px falloff
        let mut d = vec![0u8; 64 * 64 * 4]; let e = |t: f32| { let t = ((t - 0.) / 32.).clamp(0., 1.); t * t * (3. - 2. * t) };
        for y in 0..64 { for x in 0..64 { let q = |v: usize| e((v as f32 + 0.5).min(63.5 - v as f32)); d[(y * 64 + x) * 4 + 3] = (q(x) * q(y) * 255.) as u8 } }
        self.shadow = self.bitmap(&Pix { w: 64, h: 64, d });
    }
    pub fn bitmap(&self, p: &Pix) -> Option<ID2D1Bitmap> { unsafe { self.rt.CreateBitmap(D2D_SIZE_U { width: p.w, height: p.h }, Some(p.d.as_ptr() as _), p.w * 4, &D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96., dpiY: 96. }).ok() } }
    pub fn set(&mut self, m: Mx) { self.m = m; unsafe { self.rt.SetTransform(&m3(&m)) } }
    fn b(&self, c: u32) -> &ID2D1SolidColorBrush { unsafe { self.br.SetColor(&cf(c)) } &self.br }
    pub fn rect(&self, q: R, c: u32) { unsafe { self.rt.FillRectangle(&d2(q), self.b(c)) } }
    pub fn rr(&self, q: R, rad: f32, c: u32) { unsafe { self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: d2(q), radiusX: rad, radiusY: rad }, self.b(c)) } }
    pub fn rr_line(&self, q: R, rad: f32, c: u32, w: f32) { let q = q.inset(w / 2.); unsafe { self.rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: d2(q), radiusX: rad, radiusY: rad }, self.b(c), w, None) } }
    pub fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, c: u32, w: f32) { unsafe { self.rt.DrawLine(pt(x0, y0), pt(x1, y1), self.b(c), w, None) } }
    pub fn circle(&self, x: f32, y: f32, rad: f32, c: u32) { unsafe { self.rt.FillEllipse(&D2D1_ELLIPSE { point: pt(x, y), radiusX: rad, radiusY: rad }, self.b(c)) } }
    pub fn ring(&self, x: f32, y: f32, rad: f32, c: u32, w: f32) { unsafe { self.rt.DrawEllipse(&D2D1_ELLIPSE { point: pt(x, y), radiusX: rad, radiusY: rad }, self.b(c), w, None) } }
    pub fn arc(&self, x: f32, y: f32, rad: f32, from: f32, to: f32, c: u32, w: f32) { if to - from < 0.01 { return; } let n = ((to - from) * 14.).ceil() as i32; if let Some(g) = self.path(|k| unsafe { for i in 0..=n { let a = from + (to - from) * i as f32 / n as f32; let p = pt(x + a.cos() * rad, y + a.sin() * rad); if i == 0 { k.BeginFigure(p, D2D1_FIGURE_BEGIN_HOLLOW) } else { k.AddLine(p) } } k.EndFigure(D2D1_FIGURE_END_OPEN) }) { unsafe { self.rt.DrawGeometry(&g, self.b(c), w, None) } } }
    pub fn grad(&self, q: R, rad: f32, a: u32, b: u32, diag: bool) { unsafe {
        let Ok(st) = self.rt.CreateGradientStopCollection(&[D2D1_GRADIENT_STOP { position: 0., color: cf(a) }, D2D1_GRADIENT_STOP { position: 1., color: cf(b) }], D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
        let Ok(br) = self.rt.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: pt(if diag { q.right() } else { q.x }, q.y), endPoint: pt(q.x, q.bottom()) }, None, &st) else { return };
        self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: d2(q), radiusX: rad, radiusY: rad }, &br) } }
    pub fn push(&self, q: R) { unsafe { self.rt.PushAxisAlignedClip(&d2(q), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) } }
    pub fn pop(&self) { unsafe { self.rt.PopAxisAlignedClip() } }
    pub fn shadow(&self, q: R, blur: f32, dy: f32, a: f32) { let Some(b) = &self.shadow else { return }; let o = r(q.x - blur, q.y - blur + dy, q.w + 2. * blur, q.h + 2. * blur); let e = (blur * 2.).min(o.w / 2.).min(o.h / 2.);
        let xs = [(o.x, e, 0., 32.), (o.x + e, o.w - 2. * e, 31.5, 1.), (o.right() - e, e, 32., 32.)]; let ys = [(o.y, e, 0., 32.), (o.y + e, o.h - 2. * e, 31.5, 1.), (o.bottom() - e, e, 32., 32.)];
        unsafe { let am = self.rt.GetAntialiasMode(); self.rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED); for (x, w, sx, sw) in xs { for (y, h, sy, sh) in ys { if w > 0.01 && h > 0.01 { self.rt.DrawBitmap(b, Some(&d2(r(x, y, w, h))), a, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&d2(r(sx, sy, sw, sh)))) } } } self.rt.SetAntialiasMode(am) } }
    pub fn img(&self, b: &ID2D1Bitmap, q: R, src: Option<R>, op: f32) { unsafe { self.rt.DrawBitmap(b, Some(&d2(q)), op, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, src.map(|s| d2(s)).as_ref().map(|s| s as *const _)) } }
    fn tex(&self, b: &Bmp, m: Mx, op: f32) -> Option<ID2D1BitmapBrush> { unsafe { let br = self.rt.CreateBitmapBrush(b, Some(&D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR }), None).ok()?; br.SetTransform(&m3(&m)); br.SetOpacity(op); Some(br) } }
    pub fn tex_rr(&self, q: R, rad: f32, b: &Bmp, m: Mx, op: f32) { if let Some(br) = self.tex(b, m, op) { unsafe { self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: d2(q), radiusX: rad, radiusY: rad }, &br) } } }
    pub fn tex_shape(&self, k: u8, q: R, b: &Bmp, m: Mx, op: f32) { if let (Some(g), Some(br)) = (self.shape(k, q), self.tex(b, m, op)) { unsafe { self.rt.FillGeometry(&g, &br, None) } } }
    pub fn fill_shape(&self, k: u8, q: R, c: u32) { if let Some(g) = self.shape(k, q) { unsafe { self.rt.FillGeometry(&g, self.b(c), None) } } }
    pub fn tri(&self, p: [(f32, f32); 3], c: u32) { if let Some(t) = self.path(|s| unsafe { s.BeginFigure(pt(p[0].0, p[0].1), D2D1_FIGURE_BEGIN_FILLED); s.AddLine(pt(p[1].0, p[1].1)); s.AddLine(pt(p[2].0, p[2].1)); s.EndFigure(D2D1_FIGURE_END_CLOSED) }) { unsafe { self.rt.FillGeometry(&t, self.b(c), None) } } }

    // ---- paths and icons
    pub fn path(&self, f: impl FnOnce(&ID2D1GeometrySink)) -> Option<ID2D1PathGeometry> { unsafe { let g = self.f.CreatePathGeometry().ok()?; let s = g.Open().ok()?; f(&s); s.Close().ok()?; Some(g) } }
    fn svg(&self, d: &str) -> Option<ID2D1PathGeometry> { if d.is_empty() { return None; } let c = crate::svg::parse(d); self.path(|s| unsafe { s.SetFillMode(D2D1_FILL_MODE_WINDING); let mut open = false; for q in c { match q { crate::svg::Cmd::M(p) => { if open { s.EndFigure(D2D1_FIGURE_END_CLOSED) } s.BeginFigure(pt(p[0], p[1]), D2D1_FIGURE_BEGIN_FILLED); open = true } crate::svg::Cmd::L(p) => s.AddLine(pt(p[0], p[1])), crate::svg::Cmd::C(a, b, c) => s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: pt(a[0], a[1]), point2: pt(b[0], b[1]), point3: pt(c[0], c[1]) }), crate::svg::Cmd::Z => { if open { s.EndFigure(D2D1_FIGURE_END_CLOSED) } open = false } } } if open { s.EndFigure(D2D1_FIGURE_END_CLOSED) } }) }
    fn load_icon(&mut self, n: &'static str) { if self.icons.contains_key(n) { return; } let l = self.icon_src.lines().find(|l| l.split('|').next() == Some(n)); let g = match l { Some(l) => { let p: Vec<&str> = l.split('|').collect(); (self.svg(p[1]), self.svg(p[2]), self.svg(p[3])) } None => (None, None, None) }; self.icons.insert(n, g); }
    /// style: 0 outline, 1 duotone, 2 filled
    pub fn icon(&mut self, n: &'static str, x: f32, y: f32, size: f32, c: u32, style: u8) {
        self.load_icon(n); let k = size / 256.; let m = sct(k, k, x, y); let g = self.icons[n].clone();
        self.with(m, |s| unsafe { if style == 2 { if let Some(q) = &g.2 { s.rt.FillGeometry(q, s.b(c), None) } } else { if style == 1 { if let Some(q) = &g.1 { s.rt.FillGeometry(q, s.b(alpha(c, 0.22)), None) } } if let Some(q) = &g.0 { s.rt.FillGeometry(q, s.b(c), None) } } })
    }
    /// Vector ornament from the bundled icon library, drawn in a tint colour.
    pub fn decor(&mut self, name: &str, q: R, c: u32) {
        if !self.decor.contains_key(name) { let src = self.decor_src.clone(); let g = match src.get(name) { Some(p) => (self.svg(&p[0]), self.svg(&p[1]), self.svg(&p[2])), None => (None, None, None) }; self.decor.insert(name.into(), g); }
        let g = self.decor[name].clone(); let m = sct(q.w / 256., q.h / 256., q.x, q.y);
        self.with(m, |s| unsafe { if let Some(p) = &g.1 { s.rt.FillGeometry(p, s.b(alpha(c, 0.3)), None) } if let Some(p) = &g.0 { s.rt.FillGeometry(p, s.b(c), None) } })
    }

    // ---- text
    pub fn format(&mut self, font: u8, size: f32, bold: bool, al: Al, wrap: bool) -> Option<IDWriteTextFormat> {
        let a = match al { Al::Right => 0, Al::Center => 1, Al::Left => 2 }; let key = (font, (size * 64.) as u32, bold, a, wrap);
        if let Some(f) = self.fmts.get(&key) { return Some(f.clone()); } if self.fmts.len() > 600 { self.fmts.clear() }
        unsafe {
            let n = HSTRING::from(FONTS.get(font as usize).unwrap_or(&FONTS[0]).0); let w = if bold { DWRITE_FONT_WEIGHT_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
            let mk = |c: Option<&IDWriteFontCollection>, n: &HSTRING| self.dw.CreateTextFormat(n, c, w, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size.max(0.5), w!("he-IL"));
            let f = match &self.fonts { Some(c) => mk(Some(c), &n), None => mk(None, &HSTRING::from("Segoe UI")) }.ok()?;
            let _ = f.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT); let _ = f.SetTextAlignment(match al { Al::Right => DWRITE_TEXT_ALIGNMENT_LEADING, Al::Center => DWRITE_TEXT_ALIGNMENT_CENTER, Al::Left => DWRITE_TEXT_ALIGNMENT_TRAILING });
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER); let _ = f.SetWordWrapping(if wrap { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP });
            if !wrap { if let Ok(e) = self.dw.CreateEllipsisTrimmingSign(&f) { let _ = f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &e); } }
            self.fmts.insert(key, f.clone()); Some(f)
        }
    }
    pub fn layout(&mut self, s: &str, font: u8, size: f32, bold: bool, al: Al, wrap: bool, w: f32, h: f32) -> Option<IDWriteTextLayout> { let f = self.format(font, size, bold, al, wrap)?; let u: Vec<u16> = s.encode_utf16().collect(); unsafe { self.dw.CreateTextLayout(&u, &f, w.max(1.), h.max(1.)).ok() } }
    pub fn draw_layout(&self, l: &IDWriteTextLayout, x: f32, y: f32, c: u32) { unsafe { self.rt.DrawTextLayout(pt(x, y), l, self.b(c), D2D1_DRAW_TEXT_OPTIONS_NONE) } }

    // ---- album pages
    pub fn shape(&self, k: u8, q: R) -> Option<ID2D1Geometry> { unsafe {
        let m = q.w.min(q.h); let poly = |v: &[(f32, f32)]| self.path(|s| { s.BeginFigure(pt(q.x + v[0].0 * q.w, q.y + v[0].1 * q.h), D2D1_FIGURE_BEGIN_FILLED); for p in &v[1..] { s.AddLine(pt(q.x + p.0 * q.w, q.y + p.1 * q.h)) } s.EndFigure(D2D1_FIGURE_END_CLOSED) }).and_then(|g| g.cast().ok());
        let polar = |n: usize, f: &dyn Fn(f32) -> f32| { let v: Vec<(f32, f32)> = (0..n).map(|i| { let a = i as f32 / n as f32 * std::f32::consts::TAU; let k = f(a); (0.5 + a.cos() * k, 0.5 + a.sin() * k) }).collect(); poly(&v) };
        match k {
            1 => self.f.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT { rect: d2(q), radiusX: m * 0.07, radiusY: m * 0.07 }).ok()?.cast().ok(),
            2 => self.f.CreateEllipseGeometry(&D2D1_ELLIPSE { point: pt(q.cx(), q.cy()), radiusX: q.w / 2., radiusY: q.h / 2. }).ok()?.cast().ok(),
            3 => { let ry = (q.w / 2.).min(q.h * 0.6); let (c, rx) = (0.5523, q.w / 2.); self.path(|s| { s.BeginFigure(pt(q.x, q.bottom()), D2D1_FIGURE_BEGIN_FILLED); s.AddLine(pt(q.x, q.y + ry)); bez(s, pt(q.x, q.y + ry * (1. - c)), pt(q.cx() - rx * c, q.y), pt(q.cx(), q.y)); bez(s, pt(q.cx() + rx * c, q.y), pt(q.right(), q.y + ry * (1. - c)), pt(q.right(), q.y + ry)); s.AddLine(pt(q.right(), q.bottom())); s.EndFigure(D2D1_FIGURE_END_CLOSED) })?.cast().ok() }
            4 => poly(&[(0.5, 0.), (0.933, 0.25), (0.933, 0.75), (0.5, 1.), (0.067, 0.75), (0.067, 0.25)]),
            5 => self.path(|s| { let p = |x: f32, y: f32| pt(q.x + x * q.w, q.y + y * q.h); s.BeginFigure(p(0.5, 0.98), D2D1_FIGURE_BEGIN_FILLED); for (a, b, c) in [((0.2, 0.74), (0., 0.55), (0., 0.32)), ((0., 0.12), (0.14, 0.03), (0.27, 0.03)), ((0.37, 0.03), (0.46, 0.09), (0.5, 0.2)), ((0.54, 0.09), (0.63, 0.03), (0.73, 0.03)), ((0.86, 0.03), (1., 0.12), (1., 0.32)), ((1., 0.55), (0.8, 0.74), (0.5, 0.98))] { let (a, b, c): ((f32, f32), (f32, f32), (f32, f32)) = (a, b, c); s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: p(a.0, a.1), point2: p(b.0, b.1), point3: p(c.0, c.1) }) } s.EndFigure(D2D1_FIGURE_END_CLOSED) })?.cast().ok(),
            6 => polar(120, &|a| 0.455 + 0.03 * (a * 2. + 0.6).sin() + 0.015 * (a * 3. + 1.7).sin()),
            7 => { let c = m * 0.16; let (a, b) = (c / q.w, c / q.h); poly(&[(a, 0.), (1. - a, 0.), (1., b), (1., 1. - b), (1. - a, 1.), (a, 1.), (0., 1. - b), (0., b)]) }
            8 => { let c = m * 0.1; let e = c * 0.4477; let (x, y, x2, y2) = (q.x, q.y, q.right(), q.bottom()); let f = c - e; self.path(|s| { s.BeginFigure(pt(x + c, y), D2D1_FIGURE_BEGIN_FILLED); s.AddLine(pt(x2 - c, y)); bez(s, pt(x2 - c, y + f), pt(x2 - f, y + c), pt(x2, y + c)); s.AddLine(pt(x2, y2 - c)); bez(s, pt(x2 - f, y2 - c), pt(x2 - c, y2 - f), pt(x2 - c, y2)); s.AddLine(pt(x + c, y2)); bez(s, pt(x + c, y2 - f), pt(x + f, y2 - c), pt(x, y2 - c)); s.AddLine(pt(x, y + c)); bez(s, pt(x + f, y + c), pt(x + c, y + f), pt(x + c, y)); s.EndFigure(D2D1_FIGURE_END_CLOSED) })?.cast().ok() }
            9 => { let c = m * 0.45; let e = c * 0.4477; let (x, y, x2, y2) = (q.x, q.y, q.right(), q.bottom()); self.path(|s| { s.BeginFigure(pt(x, y), D2D1_FIGURE_BEGIN_FILLED); s.AddLine(pt(x2 - c, y)); bez(s, pt(x2 - e, y), pt(x2, y + e), pt(x2, y + c)); s.AddLine(pt(x2, y2)); s.AddLine(pt(x + c, y2)); bez(s, pt(x + e, y2), pt(x, y2 - e), pt(x, y2 - c)); s.EndFigure(D2D1_FIGURE_END_CLOSED) })?.cast().ok() }
            10 => polar(240, &|a| 0.468 + 0.03 * (a * 14.).cos().abs()),
            11 => poly(&[(0.5, 0.), (1., 0.5), (0.5, 1.), (0., 0.5)]),
            12 => polar(120, &|a| { let (s, c) = a.sin_cos(); 0.5 / (c.abs().powf(4.) + s.abs().powf(4.)).powf(0.25) }),
            _ => self.f.CreateRectangleGeometry(&d2(q)).ok()?.cast().ok(),
        }
    } }
    pub fn outline(&self, k: u8, q: R, c: u32, w: f32, dash: bool) { let Some(g) = self.shape(k, q) else { return }; unsafe { let st = if dash { self.f.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 4., dashStyle: D2D1_DASH_STYLE_CUSTOM, dashOffset: 0. }, Some(&[3.2, 3.4])).ok() } else { None }; self.rt.DrawGeometry(&g, self.b(c), w, st.as_ref()) } }
}

// ---- text measurements for the edit fields
pub fn lay_size(l: &Lay) -> (f32, f32) { let mut m = DWRITE_TEXT_METRICS::default(); unsafe { let _ = l.GetMetrics(&mut m); } (m.width, m.height) }
/// Prepares a layout for editing: nothing is trimmed, and several lines start at the top.
pub fn lay_edit(l: Lay, multi: bool) -> Lay { unsafe { if multi { let _ = l.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR); } let _ = l.SetTrimming(&DWRITE_TRIMMING::default(), None); } l }
/// Caret position before UTF-16 unit `c`, or after it when `after` is set: (x, y, line height).
pub fn lay_caret(l: &Lay, c: usize, after: bool) -> (f32, f32, f32) { let (mut x, mut y) = (0., 0.); let mut m = DWRITE_HIT_TEST_METRICS::default(); unsafe { let _ = l.HitTestTextPosition(c as u32, after, &mut x, &mut y, &mut m); } (x, y, m.height) }
pub fn lay_hit(l: &Lay, x: f32, y: f32) -> usize { let (mut t, mut ins) = (Default::default(), Default::default()); let mut m = DWRITE_HIT_TEST_METRICS::default(); unsafe { let _ = l.HitTestPoint(x, y, &mut t, &mut ins, &mut m); } m.textPosition as usize + if t.as_bool() { m.length as usize } else { 0 } }
pub fn lay_rects(l: &Lay, a: usize, b: usize) -> Vec<R> { let mut v = vec![DWRITE_HIT_TEST_METRICS::default(); 64]; let mut n = 0; if unsafe { l.HitTestTextRange(a as u32, (b - a) as u32, 0., 0., Some(&mut v), &mut n) }.is_err() { return vec![]; } v[..(n as usize).min(64)].iter().map(|m| r(m.left, m.top, m.width, m.height)).collect() }
