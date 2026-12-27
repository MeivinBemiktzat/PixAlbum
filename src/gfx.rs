//! Direct2D / DirectWrite drawing layer shared by the interface and the print renderer.
use crate::model::*;
use crate::album::frame_inset;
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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
pub fn r(x: f32, y: f32, w: f32, h: f32) -> R { R { x, y, w, h } }
impl R {
    pub fn has(&self, x: f32, y: f32) -> bool { x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h }
    pub fn inset(&self, d: f32) -> R { r(self.x + d, self.y + d, (self.w - 2. * d).max(0.), (self.h - 2. * d).max(0.)) }
    pub fn right(&self) -> f32 { self.x + self.w } pub fn bottom(&self) -> f32 { self.y + self.h }
    pub fn cx(&self) -> f32 { self.x + self.w / 2. } pub fn cy(&self) -> f32 { self.y + self.h / 2. }
    pub fn off(&self, x: f32, y: f32) -> R { r(self.x + x, self.y + y, self.w, self.h) }
    pub fn d2(&self) -> D2D_RECT_F { D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h } }
    pub fn and(&self, o: &R) -> R { let x = self.x.max(o.x); let y = self.y.max(o.y); r(x, y, (self.right().min(o.right()) - x).max(0.), (self.bottom().min(o.bottom()) - y).max(0.)) }
    /// Biggest rect of the given aspect centred inside.
    pub fn fit(&self, a: f32) -> R { let (w, h) = if self.w / self.h.max(0.01) > a { (self.h * a, self.h) } else { (self.w, self.w / a) }; r(self.cx() - w / 2., self.cy() - h / 2., w, h) }
}
pub fn cf(c: u32) -> D2D1_COLOR_F { D2D1_COLOR_F { a: (c >> 24) as f32 / 255., r: ((c >> 16) & 255) as f32 / 255., g: ((c >> 8) & 255) as f32 / 255., b: (c & 255) as f32 / 255. } }
pub fn alpha(c: u32, a: f32) -> u32 { (c & 0xffffff) | (((c >> 24) as f32 * a.clamp(0., 1.)) as u32) << 24 }
pub fn mixc(a: u32, b: u32, t: f32) -> u32 { let t = t.clamp(0., 1.); let f = |s: u32| { let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32); ((x + (y - x) * t) as u32) << s }; f(24) | f(16) | f(8) | f(0) }
fn pt(x: f32, y: f32) -> D2D_POINT_2F { D2D_POINT_2F { x, y } }
pub const ID: Matrix3x2 = Matrix3x2 { M11: 1., M12: 0., M21: 0., M22: 1., M31: 0., M32: 0. };
pub fn mat(a: &Matrix3x2, b: &Matrix3x2) -> Matrix3x2 { Matrix3x2 { M11: a.M11 * b.M11 + a.M12 * b.M21, M12: a.M11 * b.M12 + a.M12 * b.M22, M21: a.M21 * b.M11 + a.M22 * b.M21, M22: a.M21 * b.M12 + a.M22 * b.M22, M31: a.M31 * b.M11 + a.M32 * b.M21 + b.M31, M32: a.M31 * b.M12 + a.M32 * b.M22 + b.M32 } }
pub fn rotm(deg: f32, cx: f32, cy: f32) -> Matrix3x2 { let (s, c) = deg.to_radians().sin_cos(); Matrix3x2 { M11: c, M12: s, M21: -s, M22: c, M31: cx - cx * c + cy * s, M32: cy - cx * s - cy * c } }
fn sct(sx: f32, sy: f32, tx: f32, ty: f32) -> Matrix3x2 { Matrix3x2 { M11: sx, M12: 0., M21: 0., M22: sy, M31: tx, M32: ty } }

/// Premultiplied BGRA pixels.
pub struct Pix { pub w: u32, pub h: u32, pub d: Vec<u8> }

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

pub struct Images<'a> { pub photo: &'a mut dyn FnMut(&mut Gfx, i32, f32, u8) -> Option<ID2D1Bitmap>, pub sticker: &'a mut dyn FnMut(&mut Gfx, &str, f32) -> Option<ID2D1Bitmap>, pub bg: &'a mut dyn FnMut(&mut Gfx, &Bg, f32, f32, f32) -> Option<ID2D1Bitmap> }
type Glyph = (Option<ID2D1PathGeometry>, Option<ID2D1PathGeometry>, Option<ID2D1PathGeometry>);
pub struct Gfx { pub f: ID2D1Factory, pub dw: IDWriteFactory, fonts: Option<IDWriteFontCollection>, _loader: Option<IDWriteFontCollectionLoader>, pub rt: ID2D1RenderTarget, br: ID2D1SolidColorBrush, shadow: Option<ID2D1Bitmap>, fmts: HashMap<(u8, u32, bool, u8, bool), IDWriteTextFormat>, icons: HashMap<&'static str, Glyph>, decor: HashMap<String, Glyph>, pub m: Matrix3x2, decor_src: std::sync::Arc<HashMap<String, [String; 3]>>, icon_src: String }
#[derive(Clone, Copy, PartialEq)]
pub enum Al { Right, Center, Left }

fn bez(s: &ID2D1GeometrySink, a: D2D_POINT_2F, b: D2D_POINT_2F, c: D2D_POINT_2F) { unsafe { s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: a, point2: b, point3: c }) } }
impl Gfx {
    pub fn new(f: ID2D1Factory, rt: ID2D1RenderTarget, assets: &Path, decor_src: std::sync::Arc<HashMap<String, [String; 3]>>) -> Result<Gfx> { unsafe {
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED)?;
        let mut files: Vec<PathBuf> = std::fs::read_dir(assets.join("fonts")).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ttf"))).collect()).unwrap_or_default(); files.sort();
        let ld: IDWriteFontCollectionLoader = FontLoader(files).into();
        let fonts = dw.RegisterFontCollectionLoader(&ld).and_then(|_| { let k = 1u32; dw.CreateCustomFontCollection(&ld, &k as *const _ as *const _, 4) }).ok();
        let br = rt.CreateSolidColorBrush(&cf(!0), None)?; rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let mut g = Gfx { f, dw, fonts, _loader: Some(ld), rt, br, shadow: None, fmts: HashMap::new(), icons: HashMap::new(), decor: HashMap::new(), m: ID, decor_src, icon_src: std::fs::read_to_string(assets.join("icons.txt")).unwrap_or_default() };
        g.make_shadow(); Ok(g)
    } }
    /// Switches to a new target after the old one was lost.
    pub fn retarget(&mut self, rt: ID2D1RenderTarget) -> Result<()> { unsafe { self.br = rt.CreateSolidColorBrush(&cf(!0), None)?; rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE); } self.rt = rt; self.make_shadow(); Ok(()) }
    fn make_shadow(&mut self) { // 64px tile: a 32px box blurred with a 16px falloff
        let mut d = vec![0u8; 64 * 64 * 4]; let e = |t: f32| { let t = ((t - 0.) / 32.).clamp(0., 1.); t * t * (3. - 2. * t) };
        for y in 0..64 { for x in 0..64 { let q = |v: usize| e((v as f32 + 0.5).min(63.5 - v as f32)); d[(y * 64 + x) * 4 + 3] = (q(x) * q(y) * 255.) as u8 } }
        self.shadow = self.bitmap(&Pix { w: 64, h: 64, d });
    }
    pub fn bitmap(&self, p: &Pix) -> Option<ID2D1Bitmap> { unsafe { self.rt.CreateBitmap(D2D_SIZE_U { width: p.w, height: p.h }, Some(p.d.as_ptr() as _), p.w * 4, &D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96., dpiY: 96. }).ok() } }
    pub fn set(&mut self, m: Matrix3x2) { self.m = m; unsafe { self.rt.SetTransform(&m) } }
    pub fn with(&mut self, m: Matrix3x2, f: impl FnOnce(&mut Gfx)) { let o = self.m; self.set(mat(&m, &o)); f(self); self.set(o) }
    fn b(&self, c: u32) -> &ID2D1SolidColorBrush { unsafe { self.br.SetColor(&cf(c)) } &self.br }
    pub fn rect(&self, q: R, c: u32) { unsafe { self.rt.FillRectangle(&q.d2(), self.b(c)) } }
    pub fn rr(&self, q: R, rad: f32, c: u32) { unsafe { self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: q.d2(), radiusX: rad, radiusY: rad }, self.b(c)) } }
    pub fn rr_line(&self, q: R, rad: f32, c: u32, w: f32) { let q = q.inset(w / 2.); unsafe { self.rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: q.d2(), radiusX: rad, radiusY: rad }, self.b(c), w, None) } }
    pub fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, c: u32, w: f32) { unsafe { self.rt.DrawLine(pt(x0, y0), pt(x1, y1), self.b(c), w, None) } }
    pub fn circle(&self, x: f32, y: f32, rad: f32, c: u32) { unsafe { self.rt.FillEllipse(&D2D1_ELLIPSE { point: pt(x, y), radiusX: rad, radiusY: rad }, self.b(c)) } }
    pub fn ring(&self, x: f32, y: f32, rad: f32, c: u32, w: f32) { unsafe { self.rt.DrawEllipse(&D2D1_ELLIPSE { point: pt(x, y), radiusX: rad, radiusY: rad }, self.b(c), w, None) } }
    pub fn arc(&self, x: f32, y: f32, rad: f32, from: f32, to: f32, c: u32, w: f32) { if to - from < 0.01 { return; } let n = ((to - from) * 14.).ceil() as i32; if let Some(g) = self.path(|k| unsafe { for i in 0..=n { let a = from + (to - from) * i as f32 / n as f32; let p = pt(x + a.cos() * rad, y + a.sin() * rad); if i == 0 { k.BeginFigure(p, D2D1_FIGURE_BEGIN_HOLLOW) } else { k.AddLine(p) } } k.EndFigure(D2D1_FIGURE_END_OPEN) }) { unsafe { self.rt.DrawGeometry(&g, self.b(c), w, None) } } }
    pub fn grad(&self, q: R, rad: f32, a: u32, b: u32, diag: bool) { unsafe {
        let Ok(st) = self.rt.CreateGradientStopCollection(&[D2D1_GRADIENT_STOP { position: 0., color: cf(a) }, D2D1_GRADIENT_STOP { position: 1., color: cf(b) }], D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
        let Ok(br) = self.rt.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: pt(if diag { q.right() } else { q.x }, q.y), endPoint: pt(q.x, q.bottom()) }, None, &st) else { return };
        self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: q.d2(), radiusX: rad, radiusY: rad }, &br) } }
    pub fn push(&self, q: R) { unsafe { self.rt.PushAxisAlignedClip(&q.d2(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) } }
    pub fn pop(&self) { unsafe { self.rt.PopAxisAlignedClip() } }
    pub fn shadow(&self, q: R, blur: f32, dy: f32, a: f32) { let Some(b) = &self.shadow else { return }; let o = r(q.x - blur, q.y - blur + dy, q.w + 2. * blur, q.h + 2. * blur); let e = (blur * 2.).min(o.w / 2.).min(o.h / 2.);
        let xs = [(o.x, e, 0., 32.), (o.x + e, o.w - 2. * e, 31.5, 1.), (o.right() - e, e, 32., 32.)]; let ys = [(o.y, e, 0., 32.), (o.y + e, o.h - 2. * e, 31.5, 1.), (o.bottom() - e, e, 32., 32.)];
        unsafe { let am = self.rt.GetAntialiasMode(); self.rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED); for (x, w, sx, sw) in xs { for (y, h, sy, sh) in ys { if w > 0.01 && h > 0.01 { self.rt.DrawBitmap(b, Some(&r(x, y, w, h).d2()), a, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&r(sx, sy, sw, sh).d2())) } } } self.rt.SetAntialiasMode(am) } }
    pub fn img(&self, b: &ID2D1Bitmap, q: R, src: Option<R>, op: f32) { unsafe { self.rt.DrawBitmap(b, Some(&q.d2()), op, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, src.map(|s| s.d2()).as_ref().map(|s| s as *const _)) } }
    /// Draws a bitmap cropped to cover `q` with rounded corners. `px`,`py` choose the visible part.
    pub fn cover(&self, b: &ID2D1Bitmap, q: R, rad: f32, zoom: f32, px: f32, py: f32, op: f32) { unsafe {
        let s = b.GetSize(); let k = (q.w / s.width).max(q.h / s.height) * zoom; let (iw, ih) = (s.width * k, s.height * k);
        if let Ok(br) = self.rt.CreateBitmapBrush(b, Some(&D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR }), None) { br.SetTransform(&sct(k, k, q.x - (iw - q.w) * px, q.y - (ih - q.h) * py)); br.SetOpacity(op); self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: q.d2(), radiusX: rad, radiusY: rad }, &br) } } }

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
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, s: &str, q: R, font: u8, size: f32, bold: bool, al: Al, wrap: bool, c: u32) { if s.is_empty() { return; } if let Some(l) = self.layout(s, font, size, bold, al, wrap, q.w, q.h) { self.draw_layout(&l, q.x, q.y, c) } }
    pub fn measure(&mut self, s: &str, font: u8, size: f32, bold: bool, w: f32) -> (f32, f32) { match self.layout(s, font, size, bold, Al::Right, w < 9999., w, 10000.) { Some(l) => unsafe { let mut m = DWRITE_TEXT_METRICS::default(); let _ = l.GetMetrics(&mut m); (m.width, m.height) }, None => (0., 0.) } }

    // ---- album pages
    pub fn shape(&self, k: u8, q: R) -> Option<ID2D1Geometry> { unsafe {
        let m = q.w.min(q.h); let poly = |v: &[(f32, f32)]| self.path(|s| { s.BeginFigure(pt(q.x + v[0].0 * q.w, q.y + v[0].1 * q.h), D2D1_FIGURE_BEGIN_FILLED); for p in &v[1..] { s.AddLine(pt(q.x + p.0 * q.w, q.y + p.1 * q.h)) } s.EndFigure(D2D1_FIGURE_END_CLOSED) }).and_then(|g| g.cast().ok());
        let polar = |n: usize, f: &dyn Fn(f32) -> f32| { let v: Vec<(f32, f32)> = (0..n).map(|i| { let a = i as f32 / n as f32 * std::f32::consts::TAU; let k = f(a); (0.5 + a.cos() * k, 0.5 + a.sin() * k) }).collect(); poly(&v) };
        match k {
            1 => self.f.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT { rect: q.d2(), radiusX: m * 0.07, radiusY: m * 0.07 }).ok()?.cast().ok(),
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
            _ => self.f.CreateRectangleGeometry(&q.d2()).ok()?.cast().ok(),
        }
    } }
    fn soft(&self, k: u8, q: R, a: f32) { let m = q.w.min(q.h); if k == 0 { self.shadow(q, m * 0.07, m * 0.018, a); return; } for i in 0..6 { let d = m * (0.032 - 0.011 * i as f32); if let Some(g) = self.shape(k, q.inset(-d).off(0., m * 0.016)) { unsafe { self.rt.FillGeometry(&g, self.b(alpha(0xff000000, a * 0.115)), None) } } } }
    fn outline(&self, k: u8, q: R, c: u32, w: f32, dash: bool) { let Some(g) = self.shape(k, q) else { return }; unsafe { let st = if dash { self.f.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 4., dashStyle: D2D1_DASH_STYLE_CUSTOM, dashOffset: 0. }, Some(&[3.2, 3.4])).ok() } else { None }; self.rt.DrawGeometry(&g, self.b(c), w, st.as_ref()) } }
    /// Draws a page in mm units. The caller sets the transform; `ppm` is pixels per mm and `bleed` extends edges.
    pub fn page(&mut self, pg: &Page, w: f32, h: f32, ppm: f32, bleed: f32, im: &mut Images, hide: Option<usize>) {
        let full = r(-bleed, -bleed, w + 2. * bleed, h + 2. * bleed);
        match (im.bg)(self, &pg.bg, w, h, ppm) { Some(b) => { let s = unsafe { b.GetSize() }; let _ = s; self.img(&b, full, None, 1.) } None => self.rect(full, pg.bg.c[0]) }
        for (i, it) in pg.items.iter().enumerate() { if hide != Some(i) { self.item(it, w, h, ppm, bleed, im) } }
    }
    pub fn item(&mut self, it: &Item, pw: f32, ph: f32, ppm: f32, bleed: f32, im: &mut Images) {
        let mut q = r(it.x, it.y, it.w, it.h);
        if bleed > 0. && it.rot == 0. && matches!(it.k, Kind::Photo { shape: 0, .. } | Kind::Rect { .. }) { if q.x < 0.5 { q.w += bleed + q.x; q.x = -bleed } if q.y < 0.5 { q.h += bleed + q.y; q.y = -bleed } if q.right() > pw - 0.5 { q.w = pw + bleed - q.x } if q.bottom() > ph - 0.5 { q.h = ph + bleed - q.y } }
        let m = if it.rot != 0. { rotm(it.rot, q.cx(), q.cy()) } else { ID }; let op = it.op;
        self.with(m, |g| unsafe { match &it.k {
            Kind::Photo { ph: id, shape, frame, fcol, zoom, px, py, filter, flip } => {
                let (a, t, b) = frame_inset(it.w, it.h, *frame); let inner = r(q.x + a, q.y + t, q.w - 2. * a, q.h - t - b); let mm = q.w.min(q.h);
                if it.shadow { g.soft(*shape, q, 0.34 * op) }
                let paper = match frame { 1 | 2 | 5 | 6 | 9 => Some(*fcol), 4 => Some(0xffffffff), 7 => Some(0xff17171a), _ => None };
                if let (Some(c), Some(s)) = (paper, g.shape(*shape, q)) { g.rt.FillGeometry(&s, g.b(alpha(c, op)), None) }
                let Some(geo) = g.shape(*shape, inner) else { return };
                let need = (inner.w.max(inner.h)) * ppm * zoom; let bmp = if *id >= 0 { (im.photo)(g, *id, need, *filter) } else { None };
                match bmp { Some(bm) => { let s = bm.GetSize(); let k = (inner.w / s.width).max(inner.h / s.height) * zoom; let (iw, ih) = (s.width * k, s.height * k); let (tx, ty) = (inner.x - (iw - inner.w) * px, inner.y - (ih - inner.h) * py);
                    if let Ok(br) = g.rt.CreateBitmapBrush(&bm, Some(&D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR }), None) { let mt = if *flip { Matrix3x2 { M11: -k, M12: 0., M21: 0., M22: k, M31: inner.x + inner.w - (tx - inner.x), M32: ty } } else { sct(k, k, tx, ty) }; br.SetTransform(&mt); br.SetOpacity(op); g.rt.FillGeometry(&geo, &br, None) } }
                    None => { g.rt.FillGeometry(&geo, g.b(if *id < 0 { 0xffe3e0da } else { 0xffd9d6d0 }), None); let z = mm * 0.22; g.icon(if *id < 0 { "plus-circle" } else { "image" }, inner.cx() - z / 2., inner.cy() - z / 2., z, 0xffa49f95, 0) } }
                match frame {
                    3 => { let d = (mm * 0.018).clamp(0.6, 2.2); g.outline(*shape, q.inset(-d), *fcol, (mm * 0.004).clamp(0.2, 0.6), false) }
                    4 => { g.outline(*shape, q, *fcol, (mm * 0.007).clamp(0.3, 1.), false); g.outline(*shape, inner, *fcol, (mm * 0.003).clamp(0.15, 0.4), false) }
                    5 => { let (tw, th) = (mm * 0.26, mm * 0.075); for (cx, cy, ro) in [(q.x + tw * 0.22, q.y + th * 0.9, -42.), (q.right() - tw * 0.22, q.y + th * 0.9, 42.)] { g.with(rotm(ro, cx, cy), |g| { let t = r(cx - tw / 2., cy - th / 2., tw, th); g.rect(t, alpha(0xc8efe2b8, op)); for i in 0..9 { let x = t.x + i as f32 * tw / 9.; g.rect(r(x, t.y, tw / 18., th), 0x14ffffff) } }) } }
                    6 => { let z = mm * 0.13; for (x, y, sx, sy) in [(q.x, q.y, 1., 1.), (q.right(), q.y, -1., 1.), (q.right(), q.bottom(), -1., -1.), (q.x, q.bottom(), 1., -1.)] { let o = -z * 0.12; let p = |a: f32, b: f32| pt(x + sx * (o + a), y + sy * (o + b)); if let Some(t) = g.path(|s| { s.BeginFigure(p(0., 0.), D2D1_FIGURE_BEGIN_FILLED); s.AddLine(p(z, 0.)); s.AddLine(p(0., z)); s.EndFigure(D2D1_FIGURE_END_CLOSED) }) { g.rt.FillGeometry(&t, g.b(alpha(0xff3a2c1e, op * 0.95)), None); g.rt.DrawLine(p(z, 0.), p(0., z), g.b(0x50ffffff), z * 0.03, None) } } }
                    7 => { let hh = t * 0.42; let st = hh * 1.7; let n = (q.w / st).floor(); let x0 = q.x + (q.w - (n - 1.) * st) / 2.; for i in 0..n as i32 { let x = x0 + i as f32 * st - hh * 0.55; for y in [q.y + (t - hh) / 2., q.bottom() - (b + hh) / 2.] { g.rr(r(x, y, hh * 1.1, hh), hh * 0.2, alpha(0xfff3efe6, op)) } } }
                    8 => g.outline(*shape, q.inset((mm * 0.022).clamp(0.8, 2.5)), *fcol, (mm * 0.006).clamp(0.3, 0.8), true),
                    9 => g.outline(*shape, inner, 0x55000000, 0.25, false),
                    1 | 2 => g.outline(*shape, q, 0x18000000, 0.15, false), _ => {}
                }
            }
            Kind::Text { s, font, size, col, align, bold, back } => {
                if *back >> 24 != 0 { g.rr(q, q.h * 0.22, alpha(*back, op)) }
                let al = match align { 0 => Al::Right, 1 => Al::Center, _ => Al::Left }; g.text(s, q, *font, *size, *bold, al, true, alpha(*col, op))
            }
            Kind::Sticker { asset, tint, flip } => {
                let f = |g: &mut Gfx, im: &mut Images| if let Some(n) = asset.strip_prefix("ph:") { g.decor(n, q, alpha(if *tint >> 24 == 0 { 0xffb88a3a } else { *tint }, op)) }
                    else if let Some(b) = (im.sticker)(g, asset, q.w.max(q.h) * ppm) { let s = b.GetSize(); g.img(&b, q.fit(s.width / s.height.max(1.)), None, op) };
                if *flip { let fm = Matrix3x2 { M11: -1., M12: 0., M21: 0., M22: 1., M31: 2. * q.cx(), M32: 0. }; g.with(fm, |g| f(g, im)) } else { f(g, im) }
            }
            Kind::Rect { col, shape, line } => if let Some(s) = g.shape(*shape, q) { if *line > 0. { g.rt.DrawGeometry(&s, g.b(alpha(*col, op)), *line, None) } else { g.rt.FillGeometry(&s, g.b(alpha(*col, op)), None) } }
        } });
    }
}
impl Gfx {
    /// Fills a shape with a normalised region of a bitmap (used for face portraits).
    pub fn crop(&self, b: &ID2D1Bitmap, q: R, shape: u8, src: [f32; 4]) { unsafe {
        let s = b.GetSize(); let k = (q.w / (src[2] * s.width).max(1.)).max(q.h / (src[3] * s.height).max(1.)); let (cx, cy) = ((src[0] + src[2] / 2.) * s.width, (src[1] + src[3] / 2.) * s.height);
        let Some(g) = self.shape(shape, q) else { return }; if let Ok(br) = self.rt.CreateBitmapBrush(b, Some(&D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR }), None) { br.SetTransform(&sct(k, k, q.cx() - cx * k, q.cy() - cy * k)); self.rt.FillGeometry(&g, &br, None) } } }
    pub fn fill_shape(&self, k: u8, q: R, c: u32) { if let Some(g) = self.shape(k, q) { unsafe { self.rt.FillGeometry(&g, self.b(c), None) } } }
}
