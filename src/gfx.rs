//! Geometry helpers and album pages, shared by the interface and the print renderer.
//! The drawing itself is done by the platform: Direct2D on Windows, `px` elsewhere.
use crate::album::frame_inset;
use crate::model::*;
pub use crate::os::gfx::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
pub fn r(x: f32, y: f32, w: f32, h: f32) -> R { R { x, y, w, h } }
impl R {
    pub fn has(&self, x: f32, y: f32) -> bool { x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h }
    pub fn inset(&self, d: f32) -> R { r(self.x + d, self.y + d, (self.w - 2. * d).max(0.), (self.h - 2. * d).max(0.)) }
    pub fn right(&self) -> f32 { self.x + self.w } pub fn bottom(&self) -> f32 { self.y + self.h }
    pub fn cx(&self) -> f32 { self.x + self.w / 2. } pub fn cy(&self) -> f32 { self.y + self.h / 2. }
    pub fn off(&self, x: f32, y: f32) -> R { r(self.x + x, self.y + y, self.w, self.h) }
    pub fn and(&self, o: &R) -> R { let x = self.x.max(o.x); let y = self.y.max(o.y); r(x, y, (self.right().min(o.right()) - x).max(0.), (self.bottom().min(o.bottom()) - y).max(0.)) }
    /// Biggest rect of the given aspect centred inside.
    pub fn fit(&self, a: f32) -> R { let (w, h) = if self.w / self.h.max(0.01) > a { (self.h * a, self.h) } else { (self.w, self.w / a) }; r(self.cx() - w / 2., self.cy() - h / 2., w, h) }
}
pub fn alpha(c: u32, a: f32) -> u32 { (c & 0xffffff) | (((c >> 24) as f32 * a.clamp(0., 1.)) as u32) << 24 }
pub fn mixc(a: u32, b: u32, t: f32) -> u32 { let t = t.clamp(0., 1.); let f = |s: u32| { let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32); ((x + (y - x) * t) as u32) << s }; f(24) | f(16) | f(8) | f(0) }
/// 2x3 transform, row vectors: x' = x*a + y*c + e.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mx { pub a: f32, pub b: f32, pub c: f32, pub d: f32, pub e: f32, pub f: f32 }
pub const ID: Mx = Mx { a: 1., b: 0., c: 0., d: 1., e: 0., f: 0. };
pub fn mat(p: &Mx, q: &Mx) -> Mx { Mx { a: p.a * q.a + p.b * q.c, b: p.a * q.b + p.b * q.d, c: p.c * q.a + p.d * q.c, d: p.c * q.b + p.d * q.d, e: p.e * q.a + p.f * q.c + q.e, f: p.e * q.b + p.f * q.d + q.f } }
pub fn rotm(deg: f32, cx: f32, cy: f32) -> Mx { let (s, c) = deg.to_radians().sin_cos(); Mx { a: c, b: s, c: -s, d: c, e: cx - cx * c + cy * s, f: cy - cx * s - cy * c } }
pub fn sct(sx: f32, sy: f32, tx: f32, ty: f32) -> Mx { Mx { a: sx, b: 0., c: 0., d: sy, e: tx, f: ty } }

/// Premultiplied BGRA pixels.
pub struct Pix { pub w: u32, pub h: u32, pub d: Vec<u8> }
pub struct Images<'a> { pub photo: &'a mut dyn FnMut(&mut Gfx, i32, f32, u8) -> Option<Bmp>, pub sticker: &'a mut dyn FnMut(&mut Gfx, &str, f32) -> Option<Bmp>, pub bg: &'a mut dyn FnMut(&mut Gfx, &Bg, f32, f32, f32) -> Option<Bmp> }
#[derive(Clone, Copy, PartialEq)]
pub enum Al { Right, Center, Left }

impl Gfx {
    pub fn with(&mut self, m: Mx, f: impl FnOnce(&mut Gfx)) { let o = self.m; self.set(mat(&m, &o)); f(self); self.set(o) }
    /// Draws a bitmap cropped to cover `q` with rounded corners. `px`,`py` choose the visible part.
    pub fn cover(&mut self, b: &Bmp, q: R, rad: f32, zoom: f32, px: f32, py: f32, op: f32) { let (w, h) = bsize(b); let k = (q.w / w).max(q.h / h) * zoom; self.tex_rr(q, rad, b, sct(k, k, q.x - (w * k - q.w) * px, q.y - (h * k - q.h) * py), op) }
    /// Fills a shape with a normalised region of a bitmap (used for face portraits).
    pub fn crop(&mut self, b: &Bmp, q: R, shape: u8, src: [f32; 4]) { let (w, h) = bsize(b); let k = (q.w / (src[2] * w).max(1.)).max(q.h / (src[3] * h).max(1.)); let (cx, cy) = ((src[0] + src[2] / 2.) * w, (src[1] + src[3] / 2.) * h); self.tex_shape(shape, q, b, sct(k, k, q.cx() - cx * k, q.cy() - cy * k), 1.) }
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, s: &str, q: R, font: u8, size: f32, bold: bool, al: Al, wrap: bool, c: u32) { if s.is_empty() { return; } if let Some(l) = self.layout(s, font, size, bold, al, wrap, q.w, q.h) { self.draw_layout(&l, q.x, q.y, c) } }
    pub fn measure(&mut self, s: &str, font: u8, size: f32, bold: bool, w: f32) -> (f32, f32) { match self.layout(s, font, size, bold, Al::Right, w < 9999., w, 10000.) { Some(l) => lay_size(&l), None => (0., 0.) } }
    fn soft(&mut self, k: u8, q: R, a: f32) { let m = q.w.min(q.h); if k == 0 { self.shadow(q, m * 0.07, m * 0.018, a); return; } for i in 0..6 { let d = m * (0.032 - 0.011 * i as f32); self.fill_shape(k, q.inset(-d).off(0., m * 0.016), alpha(0xff000000, a * 0.115)) } }
    /// Draws a page in mm units. The caller sets the transform; `ppm` is pixels per mm and `bleed` extends edges.
    pub fn page(&mut self, pg: &Page, w: f32, h: f32, ppm: f32, bleed: f32, im: &mut Images, hide: Option<usize>) {
        let full = r(-bleed, -bleed, w + 2. * bleed, h + 2. * bleed);
        match (im.bg)(self, &pg.bg, w, h, ppm) { Some(b) => self.img(&b, full, None, 1.), None => self.rect(full, pg.bg.c[0]) }
        for (i, it) in pg.items.iter().enumerate() { if hide != Some(i) { self.item(it, w, h, ppm, bleed, im) } }
    }
    pub fn item(&mut self, it: &Item, pw: f32, ph: f32, ppm: f32, bleed: f32, im: &mut Images) {
        let mut q = r(it.x, it.y, it.w, it.h);
        if bleed > 0. && it.rot == 0. && matches!(it.k, Kind::Photo { shape: 0, .. } | Kind::Rect { .. }) { if q.x < 0.5 { q.w += bleed + q.x; q.x = -bleed } if q.y < 0.5 { q.h += bleed + q.y; q.y = -bleed } if q.right() > pw - 0.5 { q.w = pw + bleed - q.x } if q.bottom() > ph - 0.5 { q.h = ph + bleed - q.y } }
        let m = if it.rot != 0. { rotm(it.rot, q.cx(), q.cy()) } else { ID }; let op = it.op;
        self.with(m, |g| match &it.k {
            Kind::Photo { ph: id, shape, frame, fcol, zoom, px, py, filter, flip } => {
                let (a, t, b) = frame_inset(it.w, it.h, *frame); let inner = r(q.x + a, q.y + t, q.w - 2. * a, q.h - t - b); let mm = q.w.min(q.h);
                if it.shadow { g.soft(*shape, q, 0.34 * op) }
                let paper = match frame { 1 | 2 | 5 | 6 | 9 => Some(*fcol), 4 => Some(0xffffffff), 7 => Some(0xff17171a), _ => None };
                if let Some(c) = paper { g.fill_shape(*shape, q, alpha(c, op)) }
                let need = (inner.w.max(inner.h)) * ppm * zoom; let bmp = if *id >= 0 { (im.photo)(g, *id, need, *filter) } else { None };
                match bmp { Some(bm) => { let (bw, bh) = bsize(&bm); let k = (inner.w / bw).max(inner.h / bh) * zoom; let (tx, ty) = (inner.x - (bw * k - inner.w) * px, inner.y - (bh * k - inner.h) * py); g.tex_shape(*shape, inner, &bm, if *flip { Mx { a: -k, b: 0., c: 0., d: k, e: inner.x + inner.w - (tx - inner.x), f: ty } } else { sct(k, k, tx, ty) }, op) }
                    None => { g.fill_shape(*shape, inner, if *id < 0 { 0xffe3e0da } else { 0xffd9d6d0 }); let z = mm * 0.22; g.icon(if *id < 0 { "plus-circle" } else { "image" }, inner.cx() - z / 2., inner.cy() - z / 2., z, 0xffa49f95, 0) } }
                match frame {
                    3 => { let d = (mm * 0.018).clamp(0.6, 2.2); g.outline(*shape, q.inset(-d), *fcol, (mm * 0.004).clamp(0.2, 0.6), false) }
                    4 => { g.outline(*shape, q, *fcol, (mm * 0.007).clamp(0.3, 1.), false); g.outline(*shape, inner, *fcol, (mm * 0.003).clamp(0.15, 0.4), false) }
                    5 => { let (tw, th) = (mm * 0.26, mm * 0.075); for (cx, cy, ro) in [(q.x + tw * 0.22, q.y + th * 0.9, -42.), (q.right() - tw * 0.22, q.y + th * 0.9, 42.)] { g.with(rotm(ro, cx, cy), |g| { let t = r(cx - tw / 2., cy - th / 2., tw, th); g.rect(t, alpha(0xc8efe2b8, op)); for i in 0..9 { let x = t.x + i as f32 * tw / 9.; g.rect(r(x, t.y, tw / 18., th), 0x14ffffff) } }) } }
                    6 => { let z = mm * 0.13; for (x, y, sx, sy) in [(q.x, q.y, 1., 1.), (q.right(), q.y, -1., 1.), (q.right(), q.bottom(), -1., -1.), (q.x, q.bottom(), 1., -1.)] { let o = -z * 0.12; let p = |a: f32, b: f32| (x + sx * (o + a), y + sy * (o + b)); g.tri([p(0., 0.), p(z, 0.), p(0., z)], alpha(0xff3a2c1e, op * 0.95)); let (a, b) = (p(z, 0.), p(0., z)); g.line(a.0, a.1, b.0, b.1, 0x50ffffff, z * 0.03); } }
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
                    else if let Some(b) = (im.sticker)(g, asset, q.w.max(q.h) * ppm) { let s = bsize(&b); g.img(&b, q.fit(s.0 / s.1.max(1.)), None, op) };
                if *flip { let fm = sct(-1., 1., 2. * q.cx(), 0.); g.with(fm, |g| f(g, im)) } else { f(g, im) }
            }
            Kind::Rect { col, shape, line } => if *line > 0. { g.outline(*shape, q, alpha(*col, op), *line, false) } else { g.fill_shape(*shape, q, alpha(*col, op)) }
        });
    }
}
