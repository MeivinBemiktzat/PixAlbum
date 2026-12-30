//! Drawing on macOS, Linux and Android. The screen uses SDL's renderer (Metal, OpenGL, Vulkan or
//! software); printing uses tiny-skia. Both receive the same flattened shapes.
use super::text::{fonts, Fonts, Key, Layout};
pub use super::text::{lay_caret, lay_edit, lay_hit, lay_rects, lay_size, Lay};
use crate::gfx::{alpha, r, sct, Al, Mx, Pix, ID, R};
use sdl3_sys::everything::*;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Shader, Stroke, Transform};

type P2 = (f32, f32);
pub struct BmpI { w: u32, h: u32, px: Option<Pixmap>, tex: *mut SDL_Texture }
impl Drop for BmpI { fn drop(&mut self) { if !self.tex.is_null() && super::win::alive() { unsafe { SDL_DestroyTexture(self.tex) } } } }
pub type Bmp = Rc<BmpI>;
pub fn bsize(b: &Bmp) -> (f32, f32) { (b.w as f32, b.h as f32) }
pub enum Out { Print(Pixmap), Screen(*mut SDL_Renderer, i32) }
type Vec3 = [Option<Rc<Art>>; 3];
/// A vector picture. The number identifies it in the cache of rendered masks.
pub struct Art { id: u32, p: tiny_skia::Path }
#[derive(Clone, Copy)]
enum Ink<'a> { Flat(u32), Grad(P2, P2, u32, u32), Tex(&'a Bmp, &'a Mx, f32) }
pub struct Gfx { out: Out, pub m: Mx, fonts: &'static Fonts, icons: HashMap<&'static str, Vec3>, decor: HashMap<String, Vec3>, masks: HashMap<(u32, u32, u32), (Bmp, u64)>, lays: HashMap<Key, (Lay, u64)>, tick: u64, art: u32, shadow: Option<Bmp>, clips: Vec<R>, decor_src: Arc<HashMap<String, [String; 3]>>, icon_src: String, vb: Vec<SDL_Vertex>, ib: Vec<i32> }

fn dev(m: &Mx, p: P2) -> P2 { (p.0 * m.a + p.1 * m.c + m.e, p.0 * m.b + p.1 * m.d + m.f) }
fn inv(m: &Mx) -> Mx { let d = m.a * m.d - m.b * m.c; let d = if d.abs() < 1e-12 { 1e-12 } else { d }; let (a, b, c, e) = (m.d / d, -m.b / d, -m.c / d, m.a / d); Mx { a, b, c, d: e, e: -(m.e * a + m.f * c), f: -(m.e * b + m.f * e) } }
fn ts(m: &Mx) -> Transform { Transform::from_row(m.a, m.b, m.c, m.d, m.e, m.f) }
fn fc(c: u32) -> [f32; 4] { [((c >> 16) & 255) as f32 / 255., ((c >> 8) & 255) as f32 / 255., (c & 255) as f32 / 255., (c >> 24) as f32 / 255.] }
/// Print pixels are kept as BGRA, so red and blue trade places.
fn sk(c: u32) -> tiny_skia::Color { let q = fc(c); tiny_skia::Color::from_rgba(q[2], q[1], q[0], q[3]).unwrap_or(tiny_skia::Color::BLACK) }
fn paint<'a>(s: Shader<'a>) -> Paint<'a> { Paint { shader: s, anti_alias: true, ..Default::default() } }
fn poly_path(v: &[P2], closed: bool) -> Option<tiny_skia::Path> { let mut p = PathBuilder::new(); for (i, q) in v.iter().enumerate() { if i == 0 { p.move_to(q.0, q.1) } else { p.line_to(q.0, q.1) } } if closed { p.close() } p.finish() }
/// The falloff of a soft shadow along one axis.
fn fall(t: f32) -> f32 { let t = t.clamp(0., 1.); t * t * (3. - 2. * t) }

impl Gfx {
    pub fn new(out: Out, assets: &Path, decor_src: Arc<HashMap<String, [String; 3]>>) -> Gfx {
        let mut g = Gfx { out, m: ID, fonts: fonts(assets), icons: HashMap::new(), decor: HashMap::new(), masks: HashMap::new(), lays: HashMap::new(), tick: 0, art: 0, shadow: None, clips: vec![], decor_src, icon_src: std::fs::read_to_string(assets.join("icons.txt")).unwrap_or_default(), vb: vec![], ib: vec![] };
        g.make_shadow(); g }
    fn make_shadow(&mut self) { if let Out::Screen(..) = self.out { let mut d = vec![0u8; 64 * 64 * 4]; let q = |v: usize| fall((v as f32 + 0.5).min(63.5 - v as f32) / 32.); for y in 0..64 { for x in 0..64 { d[(y * 64 + x) * 4 + 3] = (q(x) * q(y) * 255.) as u8 } } self.shadow = self.bitmap(&Pix { w: 64, h: 64, d }) } }
    /// A picture in memory instead of the screen, for printing.
    pub fn offscreen(w: u32, h: u32, assets: &Path, decor: Arc<HashMap<String, [String; 3]>>) -> Result<Gfx, String> { let mut p = Pixmap::new(w, h).ok_or("העמוד גדול מדי")?; p.fill(tiny_skia::Color::WHITE); Ok(Gfx::new(Out::Print(p), assets, decor)) }
    pub fn finish(self) -> Result<Pix, String> { match self.out { Out::Print(p) => Ok(Pix { w: p.width(), h: p.height(), d: p.take() }), _ => Err(String::new()) } }
    /// Drops everything that lived on the graphics card after it was reset.
    pub fn lost(&mut self) { self.masks.clear(); self.lays.clear(); self.make_shadow() }
    /// Called once per frame; forgets pictures of text and icons that are no longer shown.
    pub fn next(&mut self) { self.tick += 1; let t = self.tick; if self.lays.len() > 900 { self.lays.retain(|_, v| v.1 + 90 > t) } if self.masks.len() > 700 { self.masks.retain(|_, v| v.1 + 90 > t) } self.clips.clear(); self.clip() }
    pub fn bitmap(&self, p: &Pix) -> Option<Bmp> { match self.out {
        Out::Print(_) => { let mut m = Pixmap::new(p.w, p.h)?; m.data_mut().copy_from_slice(&p.d); Some(Rc::new(BmpI { w: p.w, h: p.h, px: Some(m), tex: std::ptr::null_mut() })) }
        Out::Screen(rn, max) => unsafe { if p.w.max(p.h) as i32 > max { return self.bitmap(&super::load::shrink(p, max as u32)); }
            let t = SDL_CreateTexture(rn, SDL_PIXELFORMAT_ARGB8888, SDL_TEXTUREACCESS_STATIC, p.w as i32, p.h as i32); if t.is_null() { return None; } SDL_UpdateTexture(t, std::ptr::null(), p.d.as_ptr() as _, p.w as i32 * 4); SDL_SetTextureBlendMode(t, SDL_BLENDMODE_BLEND_PREMULTIPLIED); SDL_SetTextureScaleMode(t, SDL_SCALEMODE_LINEAR); Some(Rc::new(BmpI { w: p.w, h: p.h, px: None, tex: t })) } } }
    pub fn set(&mut self, m: Mx) { self.m = m }
    fn scale(&self) -> f32 { self.m.a.hypot(self.m.b).max(self.m.c.hypot(self.m.d)) }

    // ---- clipping
    fn clip(&self) { if let Out::Screen(rn, _) = self.out { unsafe { match self.clips.last() { Some(q) => { let (x, y) = (q.x.round() as i32, q.y.round() as i32); let c = SDL_Rect { x, y, w: (q.right().round() as i32 - x).max(0), h: (q.bottom().round() as i32 - y).max(0) }; SDL_SetRenderClipRect(rn, &c); } None => { SDL_SetRenderClipRect(rn, std::ptr::null()); } } } } }
    pub fn push(&mut self, q: R) { let (a, b) = (dev(&self.m, (q.x, q.y)), dev(&self.m, (q.right(), q.bottom()))); let q = r(a.0.min(b.0), a.1.min(b.1), (b.0 - a.0).abs(), (b.1 - a.1).abs()); let q = self.clips.last().map(|c| c.and(&q)).unwrap_or(q); self.clips.push(q); self.clip() }
    pub fn pop(&mut self) { self.clips.pop(); self.clip() }
    /// Is the box (in local units) outside the visible part?
    fn hidden(&self, a: P2, b: P2) -> bool { let Some(c) = self.clips.last() else { return false }; let v = [dev(&self.m, a), dev(&self.m, (b.0, a.1)), dev(&self.m, b), dev(&self.m, (a.0, b.1))]; let f = |k: fn(&P2) -> f32| (v.iter().map(k).fold(f32::MAX, f32::min), v.iter().map(k).fold(f32::MIN, f32::max)); let (x, y) = (f(|p| p.0), f(|p| p.1)); x.0 > c.right() + 2. || x.1 < c.x - 2. || y.0 > c.bottom() + 2. || y.1 < c.y - 2. }

    // ---- filled shapes
    fn vert(m: &Mx, ink: &Ink, d: P2, a: f32) -> SDL_Vertex {
        let l = dev(m, d); let (c, uv) = match ink {
            Ink::Flat(c) => { let c = fc(*c); (SDL_FColor { r: c[0], g: c[1], b: c[2], a: c[3] * a }, (0., 0.)) }
            Ink::Grad(p, q, c0, c1) => { let (vx, vy) = (q.0 - p.0, q.1 - p.1); let t = (((l.0 - p.0) * vx + (l.1 - p.1) * vy) / (vx * vx + vy * vy).max(1e-6)).clamp(0., 1.); let (x, y) = (fc(*c0), fc(*c1)); let f = |i: usize| x[i] + (y[i] - x[i]) * t; (SDL_FColor { r: f(0), g: f(1), b: f(2), a: f(3) * a }, (0., 0.)) }
            Ink::Tex(b, k, op) => { let p = dev(k, l); let (w, h) = bsize(b); let o = op * a; (SDL_FColor { r: o, g: o, b: o, a: o }, ((p.0.clamp(0.5, w - 0.5)) / w, (p.1.clamp(0.5, h - 0.5)) / h)) } };
        SDL_Vertex { position: SDL_FPoint { x: d.0, y: d.1 }, color: c, tex_coord: SDL_FPoint { x: uv.0, y: uv.1 } } }
    fn flush(&mut self, ink: &Ink) { let Out::Screen(rn, _) = self.out else { return }; unsafe { let t = if let Ink::Tex(b, ..) = ink { b.tex } else { std::ptr::null_mut() }; SDL_RenderGeometry(rn, t, self.vb.as_ptr(), self.vb.len() as i32, self.ib.as_ptr(), self.ib.len() as i32); } self.vb.clear(); self.ib.clear() }
    /// Fills a closed outline that is visible as a whole from the point `mid`. Edges are smoothed.
    fn poly(&mut self, v: &[P2], mid: P2, ink: Ink) {
        if v.len() < 3 { return; } if let Out::Print(px) = &mut self.out {
            let Some(p) = poly_path(v, true) else { return }; let t = ts(&self.m); let sh = match ink { Ink::Flat(c) => Shader::SolidColor(sk(c)), Ink::Grad(a, b, c0, c1) => tiny_skia::LinearGradient::new(tiny_skia::Point::from_xy(a.0, a.1), tiny_skia::Point::from_xy(b.0, b.1), vec![tiny_skia::GradientStop::new(0., sk(c0)), tiny_skia::GradientStop::new(1., sk(c1))], tiny_skia::SpreadMode::Pad, Transform::identity()).unwrap_or(Shader::SolidColor(sk(c0))), Ink::Tex(b, m, op) => { let Some(q) = &b.px else { return }; tiny_skia::Pattern::new(q.as_ref(), tiny_skia::SpreadMode::Pad, tiny_skia::FilterQuality::Bilinear, op, ts(m)) } };
            px.fill_path(&p, &paint(sh), FillRule::Winding, t, None); return; }
        let (mut a, mut b) = (v[0], v[0]); for p in v { a = (a.0.min(p.0), a.1.min(p.1)); b = (b.0.max(p.0), b.1.max(p.1)) } if self.hidden(a, b) { return; }
        let mut d: Vec<P2> = Vec::with_capacity(v.len()); for p in v { let q = dev(&self.m, *p); if d.last().is_none_or(|l: &P2| (l.0 - q.0).abs() + (l.1 - q.1).abs() > 0.02) { d.push(q) } } while d.len() > 3 && (d[0].0 - d[d.len() - 1].0).abs() + (d[0].1 - d[d.len() - 1].1).abs() < 0.02 { d.pop(); }
        let n = d.len(); if n < 3 { return; } let area: f32 = (0..n).map(|i| { let (p, q) = (d[i], d[(i + 1) % n]); p.0 * q.1 - q.0 * p.1 }).sum(); let s = if area < 0. { -1. } else { 1. };
        let im = inv(&self.m); let ti; let ink = if let Ink::Tex(b, m, op) = ink { ti = inv(m); Ink::Tex(b, &ti, op) } else { ink }; self.vb.push(Self::vert(&im, &ink, dev(&self.m, mid), 1.));
        for i in 0..n { let (p, c, q) = (d[(i + n - 1) % n], d[i], d[(i + 1) % n]); let nm = |a: P2, b: P2| { let (x, y) = (b.0 - a.0, b.1 - a.1); let l = x.hypot(y).max(1e-6); (y / l * s, -x / l * s) }; let (e, f) = (nm(p, c), nm(c, q)); let (x, y) = (e.0 + f.0, e.1 + f.1); let k = (1. / ((x * x + y * y) / 2.).max(0.35)).min(2.5) * 0.5; let o = (x * k, y * k); self.vb.push(Self::vert(&im, &ink, (c.0 - o.0, c.1 - o.1), 1.)); self.vb.push(Self::vert(&im, &ink, (c.0 + o.0, c.1 + o.1), 0.));
            let (i, j) = (1 + 2 * i as i32, 1 + 2 * ((i + 1) % n) as i32); self.ib.extend([0, i, j, i, i + 1, j, j, i + 1, j + 1]) }
        self.flush(&ink)
    }
    fn stroke(&mut self, v: &[P2], closed: bool, c: u32, w: f32) {
        if v.len() < 2 || w <= 0. { return; } if let Out::Print(px) = &mut self.out { if let Some(p) = poly_path(v, closed) { px.stroke_path(&p, &paint(Shader::SolidColor(sk(c))), &Stroke { width: w, miter_limit: 4., ..Default::default() }, ts(&self.m), None) } return; }
        let (mut a, mut b) = (v[0], v[0]); for p in v { a = (a.0.min(p.0), a.1.min(p.1)); b = (b.0.max(p.0), b.1.max(p.1)) } if self.hidden((a.0 - w, a.1 - w), (b.0 + w, b.1 + w)) { return; }
        let mut d: Vec<P2> = vec![]; for p in v { let q = dev(&self.m, *p); if d.last().is_none_or(|l| (l.0 - q.0).abs() + (l.1 - q.1).abs() > 0.02) { d.push(q) } } if closed && d.len() > 2 && (d[0].0 - d[d.len() - 1].0).abs() + (d[0].1 - d[d.len() - 1].1).abs() < 0.02 { d.pop(); } let n = d.len(); if n < 2 { return; }
        let wd = w * self.scale(); let c = if wd < 1. { alpha(c, wd) } else { c }; let hw = wd.max(1.) / 2.; let ink = Ink::Flat(c);
        for i in 0..n { let q = d[i]; let nm = |a: P2, b: P2| { let (x, y) = (b.0 - a.0, b.1 - a.1); let l = x.hypot(y).max(1e-6); (y / l, -x / l) }; let e = if i > 0 || closed { nm(d[(i + n - 1) % n], q) } else { nm(q, d[1]) }; let f = if i + 1 < n || closed { nm(q, d[(i + 1) % n]) } else { e }; let (x, y) = (e.0 + f.0, e.1 + f.1); let k = 1. / ((x * x + y * y) / 2.).max(0.35); for (o, a) in [(-hw - 0.5, 0.), (-hw + 0.5, 1.), (hw - 0.5, 1.), (hw + 0.5, 0.)] { self.vb.push(Self::vert(&ID, &ink, (q.0 + x * k * o, q.1 + y * k * o), a)) } }
        for i in 0..if closed { n } else { n - 1 } { let (a, b) = (i as i32 * 4, ((i + 1) % n) as i32 * 4); for k in 0..3 { self.ib.extend([a + k, a + k + 1, b + k, b + k, a + k + 1, b + k + 1]) } } self.flush(&ink)
    }
    fn arc_n(&self, rad: f32) -> usize { ((rad * self.scale()).abs().sqrt() * 1.7).ceil().clamp(2., 48.) as usize }
    fn rr_pts(&self, q: R, rad: f32) -> Vec<P2> { let rad = rad.min(q.w / 2.).min(q.h / 2.); if rad <= 0.01 { return vec![(q.x, q.y), (q.right(), q.y), (q.right(), q.bottom()), (q.x, q.bottom())]; } let n = self.arc_n(rad); let mut v = Vec::with_capacity(4 * n + 4); for (k, (cx, cy)) in [(q.right() - rad, q.bottom() - rad), (q.x + rad, q.bottom() - rad), (q.x + rad, q.y + rad), (q.right() - rad, q.y + rad)].into_iter().enumerate() { for i in 0..=n { let (s, c) = ((k as f32 + i as f32 / n as f32) * std::f32::consts::FRAC_PI_2).sin_cos(); v.push((cx + c * rad, cy + s * rad)) } } v }
    fn oval(&self, x: f32, y: f32, rx: f32, ry: f32) -> Vec<P2> { let n = self.arc_n(rx.max(ry)) * 4; (0..n).map(|i| { let (s, c) = (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos(); (x + c * rx, y + s * ry) }).collect() }
    pub fn rect(&mut self, q: R, c: u32) { self.rr(q, 0., c) }
    pub fn rr(&mut self, q: R, rad: f32, c: u32) { if c >> 24 == 0 || q.w <= 0. || q.h <= 0. { return; } let v = self.rr_pts(q, rad); self.poly(&v, (q.cx(), q.cy()), Ink::Flat(c)) }
    pub fn rr_line(&mut self, q: R, rad: f32, c: u32, w: f32) { if c >> 24 == 0 { return; } let v = self.rr_pts(q.inset(w / 2.), rad); self.stroke(&v, true, c, w) }
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: u32, w: f32) { self.stroke(&[(x0, y0), (x1, y1)], false, c, w) }
    pub fn circle(&mut self, x: f32, y: f32, rad: f32, c: u32) { let v = self.oval(x, y, rad, rad); self.poly(&v, (x, y), Ink::Flat(c)) }
    pub fn ring(&mut self, x: f32, y: f32, rad: f32, c: u32, w: f32) { let v = self.oval(x, y, rad, rad); self.stroke(&v, true, c, w) }
    pub fn arc(&mut self, x: f32, y: f32, rad: f32, from: f32, to: f32, c: u32, w: f32) { if to - from < 0.01 { return; } let n = ((to - from) * 14.).ceil() as i32; let v: Vec<P2> = (0..=n).map(|i| { let a = from + (to - from) * i as f32 / n as f32; (x + a.cos() * rad, y + a.sin() * rad) }).collect(); self.stroke(&v, false, c, w) }
    pub fn grad(&mut self, q: R, rad: f32, a: u32, b: u32, diag: bool) { let v = self.rr_pts(q, rad); self.poly(&v, (q.cx(), q.cy()), Ink::Grad((if diag { q.right() } else { q.x }, q.y), (q.x, q.bottom()), a, b)) }
    pub fn tri(&mut self, p: [P2; 3], c: u32) { self.poly(&p, ((p[0].0 + p[1].0 + p[2].0) / 3., (p[0].1 + p[1].1 + p[2].1) / 3.), Ink::Flat(c)) }
    pub fn tex_rr(&mut self, q: R, rad: f32, b: &Bmp, m: Mx, op: f32) { let v = self.rr_pts(q, rad); self.poly(&v, (q.cx(), q.cy()), Ink::Tex(b, &m, op)) }
    pub fn img(&mut self, b: &Bmp, q: R, src: Option<R>, op: f32) { let (w, h) = bsize(b); let s = src.unwrap_or(r(0., 0., w, h)); let (kx, ky) = (q.w / s.w, q.h / s.h); self.tex_rr(q, 0., b, sct(kx, ky, q.x - s.x * kx, q.y - s.y * ky), op) }
    pub fn shadow(&mut self, q: R, blur: f32, dy: f32, a: f32) {
        let o = r(q.x - blur, q.y - blur + dy, q.w + 2. * blur, q.h + 2. * blur); let e = (blur * 2.).min(o.w / 2.).min(o.h / 2.); if e <= 0. { return; }
        if let Out::Print(px) = &mut self.out {
            let c = [dev(&self.m, (o.x, o.y)), dev(&self.m, (o.right(), o.y)), dev(&self.m, (o.right(), o.bottom())), dev(&self.m, (o.x, o.bottom()))]; let (w, h) = (px.width() as f32, px.height() as f32); let f = |k: fn(&P2) -> f32, m: f32| (c.iter().map(k).fold(f32::MAX, f32::min).clamp(0., m) as usize, c.iter().map(k).fold(0., f32::max).ceil().clamp(0., m) as usize); let ((x0, x1), (y0, y1)) = (f(|p| p.0, w), f(|p| p.1, h)); let im = inv(&self.m); let st = px.width() as usize * 4; let d = px.data_mut();
            for y in y0..y1 { for x in x0..x1 { let l = dev(&im, (x as f32 + 0.5, y as f32 + 0.5)); let k = fall((l.0 - o.x).min(o.right() - l.0) / e) * fall((l.1 - o.y).min(o.bottom() - l.1) / e) * a; if k > 0.001 { let i = y * st + x * 4; for c in 0..3 { d[i + c] = (d[i + c] as f32 * (1. - k) + 0.5) as u8 } } } } return; }
        if self.hidden((o.x, o.y), (o.right(), o.bottom())) { return; } let Some(b) = self.shadow.clone() else { return }; let c = SDL_FColor { r: a, g: a, b: a, a };
        let xs = [(o.x, 0.5), (o.x + e, 32.), (o.right() - e, 32.), (o.right(), 63.5)]; let ys = [(o.y, 0.5), (o.y + e, 32.), (o.bottom() - e, 32.), (o.bottom(), 63.5)]; for (y, v) in ys { for (x, u) in xs { let p = dev(&self.m, (x, y)); self.vb.push(SDL_Vertex { position: SDL_FPoint { x: p.0, y: p.1 }, color: c, tex_coord: SDL_FPoint { x: u / 64., y: v / 64. } }) } }
        for y in 0..3 { for x in 0..3 { let i = y * 4 + x; self.ib.extend([i, i + 1, i + 4, i + 4, i + 1, i + 5]) } } self.flush(&Ink::Tex(&b, &ID, 1.))
    }

    // ---- icons and ornaments
    fn svg(&mut self, d: &str) -> Option<Rc<Art>> { use crate::svg::Cmd; if d.is_empty() { return None; } let mut p = PathBuilder::new(); for q in crate::svg::parse(d) { match q { Cmd::M(a) => p.move_to(a[0], a[1]), Cmd::L(a) => p.line_to(a[0], a[1]), Cmd::C(a, b, c) => p.cubic_to(a[0], a[1], b[0], b[1], c[0], c[1]), Cmd::Z => p.close() } } self.art += 1; Some(Rc::new(Art { id: self.art, p: p.finish()? })) }
    /// Fills a 256-unit drawing placed at `q`.
    fn art(&mut self, a: &Option<Rc<Art>>, q: R, c: u32) {
        let Some(a) = a else { return }; if c >> 24 == 0 || q.w <= 0. || q.h <= 0. { return; } let m = crate::gfx::mat(&sct(q.w / 256., q.h / 256., q.x, q.y), &self.m);
        if let Out::Print(px) = &mut self.out { px.fill_path(&a.p, &paint(Shader::SolidColor(sk(c))), FillRule::Winding, ts(&m), None); return; }
        if self.hidden((q.x, q.y), (q.right(), q.bottom())) { return; } let (w, h) = ((m.a.hypot(m.b) * 256.).ceil().clamp(1., 2000.), (m.c.hypot(m.d) * 256.).ceil().clamp(1., 2000.)); let k = (a.id, w as u32, h as u32); let t = self.tick;
        if !self.masks.contains_key(&k) { let Some(mut p) = Pixmap::new(k.1 + 2, k.2 + 2) else { return }; p.fill_path(&a.p, &paint(Shader::SolidColor(tiny_skia::Color::WHITE)), FillRule::Winding, Transform::from_row(w / 256., 0., 0., h / 256., 1., 1.), None); let Some(b) = self.bitmap(&Pix { w: k.1 + 2, h: k.2 + 2, d: p.take() }) else { return }; self.masks.insert(k, (b, t)); }
        let e = self.masks.get_mut(&k).unwrap(); e.1 = t; let b = e.0.clone(); let (dx, dy) = (q.w / w, q.h / h); self.stamp(&b, r(q.x - dx, q.y - dy, q.w + 2. * dx, q.h + 2. * dy), c)
    }
    /// Draws a white mask in a colour. Without rotation it lands exactly on screen pixels.
    fn stamp(&mut self, b: &Bmp, q: R, c: u32) {
        let f = fc(c); let k = SDL_FColor { r: f[0] * f[3], g: f[1] * f[3], b: f[2] * f[3], a: f[3] }; let mut v = [dev(&self.m, (q.x, q.y)), dev(&self.m, (q.right(), q.y)), dev(&self.m, (q.right(), q.bottom())), dev(&self.m, (q.x, q.bottom()))];
        if self.m.b == 0. && self.m.c == 0. && self.m.a > 0. && self.m.d > 0. { let (w, h) = (v[1].0 - v[0].0, v[3].1 - v[0].1); if (w - b.w as f32).abs() < 1.1 && (h - b.h as f32).abs() < 1.1 { let (x, y) = (v[0].0.round(), v[0].1.round()); let (w, h) = bsize(b); v = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)] } }
        for (p, u) in v.into_iter().zip([(0., 0.), (1., 0.), (1., 1.), (0., 1.)]) { self.vb.push(SDL_Vertex { position: SDL_FPoint { x: p.0, y: p.1 }, color: k, tex_coord: SDL_FPoint { x: u.0, y: u.1 } }) } self.ib.extend([0, 1, 2, 0, 2, 3]); self.flush(&Ink::Tex(b, &ID, 1.)) }
    /// style: 0 outline, 1 duotone, 2 filled
    pub fn icon(&mut self, n: &'static str, x: f32, y: f32, size: f32, c: u32, style: u8) {
        if !self.icons.contains_key(n) { let l: Vec<String> = self.icon_src.lines().find(|l| l.split('|').next() == Some(n)).map(|l| l.split('|').skip(1).map(String::from).collect()).unwrap_or_default(); let mut f = |i: usize| l.get(i).and_then(|d| self.svg(d)); let g = [f(0), f(1), f(2)]; self.icons.insert(n, g); }
        let g = self.icons[n].clone(); let q = r(x, y, size, size); if style == 2 { self.art(&g[2], q, c) } else { if style == 1 { self.art(&g[1], q, alpha(c, 0.22)) } self.art(&g[0], q, c) } }
    /// Vector ornament from the bundled icon library, drawn in a tint colour.
    pub fn decor(&mut self, name: &str, q: R, c: u32) { if !self.decor.contains_key(name) { let src = self.decor_src.clone(); let g = match src.get(name) { Some(p) => [self.svg(&p[0]), self.svg(&p[1]), None], None => [None, None, None] }; self.decor.insert(name.into(), g); } let g = self.decor[name].clone(); self.art(&g[1], q, alpha(c, 0.3)); self.art(&g[0], q, c) }

    // ---- text
    #[allow(clippy::too_many_arguments)]
    pub fn layout(&mut self, s: &str, font: u8, size: f32, bold: bool, al: Al, wrap: bool, w: f32, h: f32) -> Option<Lay> {
        let k = Key { s: s.into(), font, size: size.max(0.5).to_bits(), bold, al: match al { Al::Right => 0, Al::Center => 1, Al::Left => 2 }, wrap, w: w.max(1.).to_bits(), h: h.max(1.).to_bits(), near: false, trim: !wrap }; let t = self.tick; if let Some(e) = self.lays.get_mut(&k) { e.1 = t; return Some(e.0.clone()); } let l = Rc::new(Layout::new(self.fonts, k.clone())?); self.lays.insert(k, (l.clone(), t)); Some(l) }
    pub fn draw_layout(&mut self, l: &Lay, x: f32, y: f32, c: u32) {
        if c >> 24 == 0 { return; } if let Out::Print(px) = &mut self.out { let m = ts(&self.m); let p = paint(Shader::SolidColor(sk(c))); l.each(|g, t| px.fill_path(g, &p, FillRule::Winding, m.pre_translate(x, y).pre_concat(t), None)); return; }
        let s = self.scale(); let old = l.tex.borrow().as_ref().filter(|t| (t.0 / s - 1.).abs() < 0.004).map(|t| (t.1.clone(), t.2, t.3));
        let (b, ox, oy) = match old { Some(t) => t, None => { let Some(q) = l.ink() else { return }; let (x0, y0) = ((q.x * s).floor() - 1., (q.y * s).floor() - 1.); let (w, h) = ((q.right() * s).ceil() + 1. - x0, (q.bottom() * s).ceil() + 1. - y0); let Some(mut p) = Pixmap::new(w.min(8000.) as u32, h.min(8000.) as u32) else { return }; let k = paint(Shader::SolidColor(tiny_skia::Color::WHITE)); let m = Transform::from_row(s, 0., 0., s, -x0, -y0); l.each(|g, t| p.fill_path(g, &k, FillRule::Winding, m.pre_concat(t), None)); let (w, h) = (p.width(), p.height()); let Some(b) = self.bitmap(&Pix { w, h, d: p.take() }) else { return }; *l.tex.borrow_mut() = Some((s, b.clone(), x0 / s, y0 / s)); (b, x0 / s, y0 / s) } };
        let q = r(x + ox, y + oy, b.w as f32 / s, b.h as f32 / s); if !self.hidden((q.x, q.y), (q.right(), q.bottom())) { self.stamp(&b, q, c) }
    }

    // ---- photo shapes
    fn shape(&self, k: u8, q: R) -> Vec<P2> {
        let m = q.w.min(q.h); let poly = |v: &[P2]| v.iter().map(|p| (q.x + p.0 * q.w, q.y + p.1 * q.h)).collect::<Vec<_>>(); let polar = |n: usize, f: &dyn Fn(f32) -> f32| poly(&(0..n).map(|i| { let a = i as f32 / n as f32 * std::f32::consts::TAU; let k = f(a); (0.5 + a.cos() * k, 0.5 + a.sin() * k) }).collect::<Vec<_>>());
        let n = self.arc_n(m / 3.).max(8); let bez = |v: &mut Vec<P2>, a: P2, b: P2, c: P2| { let p = *v.last().unwrap(); for i in 1..=n { let t = i as f32 / n as f32; let u = 1. - t; let (k0, k1, k2, k3) = (u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t); v.push((p.0 * k0 + a.0 * k1 + b.0 * k2 + c.0 * k3, p.1 * k0 + a.1 * k1 + b.1 * k2 + c.1 * k3)) } }; let (x, y, x2, y2) = (q.x, q.y, q.right(), q.bottom());
        match k {
            1 => self.rr_pts(q, m * 0.07), 2 => self.oval(q.cx(), q.cy(), q.w / 2., q.h / 2.),
            3 => { let ry = (q.w / 2.).min(q.h * 0.6); let (c, rx) = (0.5523, q.w / 2.); let mut v = vec![(x, y2), (x, y + ry)]; bez(&mut v, (x, y + ry * (1. - c)), (q.cx() - rx * c, y), (q.cx(), y)); bez(&mut v, (q.cx() + rx * c, y), (x2, y + ry * (1. - c)), (x2, y + ry)); v.push((x2, y2)); v }
            4 => poly(&[(0.5, 0.), (0.933, 0.25), (0.933, 0.75), (0.5, 1.), (0.067, 0.75), (0.067, 0.25)]),
            5 => { let p = |a: f32, b: f32| (x + a * q.w, y + b * q.h); let mut v = vec![p(0.5, 0.98)]; for (a, b, c) in [((0.2, 0.74), (0., 0.55), (0., 0.32)), ((0., 0.12), (0.14, 0.03), (0.27, 0.03)), ((0.37, 0.03), (0.46, 0.09), (0.5, 0.2)), ((0.54, 0.09), (0.63, 0.03), (0.73, 0.03)), ((0.86, 0.03), (1., 0.12), (1., 0.32)), ((1., 0.55), (0.8, 0.74), (0.5, 0.98))] { let (a, b, c): (P2, P2, P2) = (a, b, c); bez(&mut v, p(a.0, a.1), p(b.0, b.1), p(c.0, c.1)) } v.pop(); v }
            6 => polar(120, &|a| 0.455 + 0.03 * (a * 2. + 0.6).sin() + 0.015 * (a * 3. + 1.7).sin()),
            7 => { let c = m * 0.16; let (a, b) = (c / q.w, c / q.h); poly(&[(a, 0.), (1. - a, 0.), (1., b), (1., 1. - b), (1. - a, 1.), (a, 1.), (0., 1. - b), (0., b)]) }
            8 => { let c = m * 0.1; let f = c * 0.5523; let mut v = vec![(x + c, y), (x2 - c, y)]; bez(&mut v, (x2 - c, y + f), (x2 - f, y + c), (x2, y + c)); v.push((x2, y2 - c)); bez(&mut v, (x2 - f, y2 - c), (x2 - c, y2 - f), (x2 - c, y2)); v.push((x + c, y2)); bez(&mut v, (x + c, y2 - f), (x + f, y2 - c), (x, y2 - c)); v.push((x, y + c)); bez(&mut v, (x + f, y + c), (x + c, y + f), (x + c, y)); v.pop(); v }
            9 => { let c = m * 0.45; let e = c * 0.4477; let mut v = vec![(x, y), (x2 - c, y)]; bez(&mut v, (x2 - e, y), (x2, y + e), (x2, y + c)); v.extend([(x2, y2), (x + c, y2)]); bez(&mut v, (x + e, y2), (x, y2 - e), (x, y2 - c)); v }
            10 => polar(240, &|a| 0.468 + 0.03 * (a * 14.).cos().abs()), 11 => poly(&[(0.5, 0.), (1., 0.5), (0.5, 1.), (0., 0.5)]),
            12 => polar(120, &|a| { let (s, c) = a.sin_cos(); 0.5 / (c.abs().powf(4.) + s.abs().powf(4.)).powf(0.25) }), _ => self.rr_pts(q, 0.),
        } }
    pub fn fill_shape(&mut self, k: u8, q: R, c: u32) { if c >> 24 != 0 && q.w > 0. && q.h > 0. { let v = self.shape(k, q); self.poly(&v, (q.cx(), q.cy()), Ink::Flat(c)) } }
    pub fn tex_shape(&mut self, k: u8, q: R, b: &Bmp, m: Mx, op: f32) { let v = self.shape(k, q); self.poly(&v, (q.cx(), q.cy()), Ink::Tex(b, &m, op)) }
    pub fn outline(&mut self, k: u8, q: R, c: u32, w: f32, dash: bool) {
        let v = self.shape(k, q); if !dash { return self.stroke(&v, true, c, w); } let (on, off) = (3.2 * w, 3.4 * w); let mut left = on; let mut draw = true; let mut part = vec![v[0]];
        for i in 0..v.len() { let (a, b) = (v[i], v[(i + 1) % v.len()]); let l = (b.0 - a.0).hypot(b.1 - a.1); let mut t = 0.; while l - t > left { t += left; let p = (a.0 + (b.0 - a.0) * t / l, a.1 + (b.1 - a.1) * t / l); if draw { part.push(p); self.dash(&part, c, w); part.clear() } else { part = vec![p] } draw = !draw; left = if draw { on } else { off } } left -= l - t; if draw { part.push(b) } } if draw && part.len() > 1 { self.dash(&part, c, w) } }
    fn dash(&mut self, v: &[P2], c: u32, w: f32) { self.stroke(v, false, c, w); for p in [v[0], v[v.len() - 1]] { self.circle(p.0, p.1, w / 2., c) } }
}
