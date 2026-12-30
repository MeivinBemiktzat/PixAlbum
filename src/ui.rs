//! Small immediate-mode toolkit: right-to-left widgets with smooth animation.
use crate::gfx::*;
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub struct Pal { pub bg: u32, pub card: u32, pub ink: u32, pub sub: u32, pub line: u32, pub side0: u32, pub side1: u32, pub ac: u32, pub ac2: u32, pub gold: u32, pub soft: u32, pub hover: u32, pub field: u32, pub bad: u32, pub good: u32 }
pub const LIGHT: Pal = Pal { bg: 0xfff6f4f0, card: 0xffffffff, ink: 0xff1f2333, sub: 0xff74798a, line: 0xffe6e1d8, side0: 0xff171b36, side1: 0xff33275c, ac: 0xff5b45d6, ac2: 0xff8d5be8, gold: 0xffd6a84f, soft: 0xffeeebfb, hover: 0xfff3f0ea, field: 0xfffaf9f6, bad: 0xffd0455b, good: 0xff2f9d74 };
pub const DARK: Pal = Pal { bg: 0xff14151f, card: 0xff1f212f, ink: 0xfff1f0f6, sub: 0xff9b9fb3, line: 0xff31344a, side0: 0xff0d0f1d, side1: 0xff221a42, ac: 0xff7d68f0, ac2: 0xffa476f2, gold: 0xffe0b662, soft: 0xff2d2a4a, hover: 0xff292c3e, field: 0xff181a26, bad: 0xffe8667a, good: 0xff4fc195 };

#[derive(Default, Clone)]
pub struct Input { pub x: f32, pub y: f32, pub down: bool, pub press: bool, pub release: bool, pub dbl: bool, pub rpress: bool, pub wheel: f32, pub ctrl: bool, pub shift: bool, pub alt: bool, pub keys: Vec<(u16, bool, bool)>, pub chars: Vec<u16>, pub drops: Vec<String>, /// Touch screens: `long` is a long press, `cancel` ends a press without a click, `pan` is a two-finger move, `back` the back button.
    pub touch: bool, pub long: bool, pub cancel: bool, pub back: bool, pub pan: (f32, f32) }
impl Input { pub fn clear(&mut self) { self.long = false; self.cancel = false; self.back = false; self.pan = (0., 0.); self.press = false; self.release = false; self.dbl = false; self.rpress = false; self.wheel = 0.; self.keys.clear(); self.chars.clear(); self.drops.clear() } pub fn key(&self, vk: u16) -> bool { self.keys.iter().any(|k| k.0 == vk) } pub fn ctrl_key(&self, vk: u16) -> bool { self.keys.iter().any(|k| k.0 == vk && k.1) } }
#[derive(Clone, Copy, PartialEq)]
pub enum Bk { Primary, Soft, Ghost, Danger, Gold }
struct Menu { id: u64, at: R, items: Vec<String>, sel: usize, scroll: f32, age: f32 }
#[derive(Default)]
struct Ed { caret: usize, anchor: usize, scroll: f32, blink: f32, undo: Vec<Vec<u16>> }
pub struct Ui { pub g: Gfx, pub p: Pal, pub i: Input, pub w: f32, pub h: f32, pub t: f64, pub dt: f32, pub on: bool, pub anim_on: bool, pub active: u64, pub focus: u64, pub cursor: u8, pub clip: Vec<R>, an: HashMap<u64, f32>, sc: HashMap<u64, (f32, f32)>, menu: Option<Menu>, menu_res: Option<(u64, usize)>, tip: Option<(String, R)>, tip_t: (u64, f32), toasts: Vec<(String, u8, f32)>, pub toast_y: f32, ed: Ed, pub clipboard: Option<fn(Option<&str>) -> Option<String>>, pub key_used: bool, /// Narrow layout for phones held upright.
    pub slim: bool, pub kb: bool, pub leave: bool, pub secret: bool, /// The pressed control keeps the finger; otherwise a moving finger scrolls.
    pub grab: bool, sw: Sw, /// Edit commands above a text field on a touch screen, and keys they send.
    bar: Option<(u64, R, bool)>, send: Vec<(u16, bool, bool)>, focus0: u64 }
/// A finger on the screen. `st`: 0 not decided, 1 starts to move up or down, 2 starts to move sideways, 3 scrolls.
#[derive(Default)]
struct Sw { st: u8, dbl: bool, own: u64, at: (f32, f32), last: (f32, f32), d: (f32, f32), v: (f32, f32), long: bool, fling: HashMap<u64, f32> }
/// Marks a finger that scrolls, so nothing under it is pressed.
const SWIPE: u64 = u64::MAX;
pub fn id(s: &str, n: usize) -> u64 { let mut h = 0xcbf29ce484222325u64; for b in s.bytes() { h = (h ^ b as u64).wrapping_mul(0x100000001b3) } (h ^ n as u64).wrapping_mul(0x100000001b3) | 1 }

/// Adapts wording to the system. Used only on the program's own sentences, never on the user's text.
pub fn say(s: &str) -> std::borrow::Cow<'_, str> {
    if cfg!(windows) { return s.into(); } let key = [(", מוצפן בחשבון ה־Windows שלכם", if cfg!(target_os = "android") { ", מוצפן במאגר המפתחות של Android" } else { ", מוצפן במפתח שרק המשתמש שלכם יכול לקרוא" })];
    const MAC: &[(&str, &str)] = &[("Ctrl", "Cmd")]; const NONE: &[(&str, &str)] = &[];
    const PHONE: &[(&str, &str)] = &[(" (Ctrl+Z)", ""), (" (Ctrl+Y)", ""), (" (Ctrl+D)", ""), (" (Ctrl+V)", " בלחיצה ארוכה"), (" (Delete)", ""), ("עם Ctrl+Z", "בכפתור הביטול"), ("Ctrl ולחיצה", "לחיצה ארוכה"), (", או לגרור אותה לכאן", ""), ("אפשר גם לגרור לכאן תיקייה", "בוחרים תיקייה מהמכשיר"), (", או גררו לכאן קובץ GGUF", ""), ("גררו תמונה לעמוד, או לחצו להוספה", "לחצו להוספה, או לחצו לחיצה ארוכה וגררו"), ("גררו אליו תמונות", "בחרו לו תמונות"), ("להעתיק ממחשב אחר", "להעתיק מהמחשב"), ("במחשב", "במכשיר"), ("המחשב", "המכשיר"), ("בכרטיס המסך", "במעבד הגרפי"), ("בכונן שאינו מחובר", "בכרטיס זיכרון שהוצא"), ("בכונן", "במכשיר")];
    let list = if crate::os::phone() { PHONE } else if cfg!(target_os = "macos") { MAC } else { NONE }; let mut o = std::borrow::Cow::Borrowed(s); for (a, b) in key.iter().chain(list) { if o.contains(a) { o = o.replace(a, b).into() } } o }

impl Ui {
    pub fn new(g: Gfx) -> Ui { Ui { g, p: LIGHT, i: Input::default(), w: 0., h: 0., t: 0., dt: 0.016, on: true, anim_on: false, active: 0, focus: 0, cursor: 0, clip: vec![], an: HashMap::new(), sc: HashMap::new(), menu: None, menu_res: None, tip: None, tip_t: (0, 0.), toasts: vec![], toast_y: 34., ed: Ed::default(), clipboard: None, key_used: false, slim: false, kb: false, leave: false, secret: false, grab: false, sw: Sw::default(), bar: None, send: vec![], focus0: 0 } }
    pub fn begin(&mut self, w: f32, h: f32, dt: f32) { self.w = w; self.h = h; self.dt = dt.clamp(0.001, 0.05); self.t += dt.clamp(0.001, 5.) as f64; self.toast_y = 34.; self.anim_on = false; self.cursor = 0; self.tip = None; self.on = self.menu.is_none(); self.key_used = false; self.clip.clear(); self.focus0 = self.focus; self.finger(); self.i.keys.append(&mut self.send); self.edit_bar(false) }
    fn finger(&mut self) {
        let (p, i) = ((self.i.x, self.i.y), &self.i); let s = &mut self.sw; if i.press { *s = Sw { at: p, last: p, dbl: i.dbl, ..Sw::default() }; self.grab = false } if !i.touch { return; } s.d = (0., 0.); if i.long { s.long = true }
        if i.down || i.release { s.d = (p.0 - s.last.0, p.1 - s.last.1); s.last = p; let k = (self.dt * 22.).min(1.); if i.down { s.v = (s.v.0 + (s.d.0 / self.dt - s.v.0) * k, s.v.1 + (s.d.1 / self.dt - s.v.1) * k) } let (x, y) = ((p.0 - s.at.0).abs(), (p.1 - s.at.1).abs()); if s.st == 0 && !self.grab && x.max(y) > 9. { s.st = if y >= x { 1 } else { 2 } } }
        // a long press showed a hint or a preview; lifting the finger does nothing more
        if i.release && s.long && !self.grab { self.active = SWIPE } if i.cancel && self.active != 0 { self.active = SWIPE } }
    /// Movement of a finger that scrolls inside `q`, and whether it was just lifted.
    pub fn swipe(&mut self, i: u64, q: R) -> Option<((f32, f32), bool)> { if !self.i.touch || self.sw.st != 3 || !self.on { return None; } if self.sw.own == 0 && q.has(self.sw.at.0, self.sw.at.1) && self.clip.last().is_none_or(|c| c.has(self.sw.at.0, self.sw.at.1)) { self.sw.own = i } if self.sw.own != i { return None; } Some((self.sw.d, self.i.release)) }
    /// Is the finger resting on this place? Used to pick things up with a long press.
    pub fn held_long(&self, q: R) -> bool { self.i.touch && self.sw.long && self.i.down && q.has(self.sw.at.0, self.sw.at.1) }
    /// A quick sideways move inside `q`: 1 to the left, -1 to the right.
    pub fn flick(&mut self, i: u64, q: R) -> i32 { match self.swipe(i, q) { Some((_, true)) => { let (x, y) = (self.sw.last.0 - self.sw.at.0, self.sw.last.1 - self.sw.at.1); if x.abs() > 40. && x.abs() > y.abs() * 1.3 { if x < 0. { 1 } else { -1 } } else { 0 } } _ => 0 } }
    /// Sideways speed of the finger that was just lifted.
    pub fn speed(&self) -> f32 { self.sw.v.0 }
    /// A second tap in the same place, just lifted.
    pub fn tap2(&self) -> bool { self.i.touch && self.i.release && self.sw.dbl && (self.sw.last.0 - self.sw.at.0).hypot(self.sw.last.1 - self.sw.at.1) < 9. }
    /// Commands above a text field: opened by a long press, since there are no keyboard shortcuts.
    fn edit_bar(&mut self, draw: bool) {
        let Some((f, q, on)) = self.bar else { return }; if self.focus != f { self.bar = None; return; } let it = [("הדבקה", 0x56u16), ("העתקה", 0x43), ("גזירה", 0x58), ("הכול", 0x41)]; let w = (self.w - 16.).min(280.); let b = r((q.cx() - w / 2.).clamp(8., (self.w - w - 8.).max(8.)), if q.y > 52. { q.y - 48. } else { q.bottom() + 6. }, w, 42.); let z = w / 4.;
        if draw { self.g.shadow(b, 14., 5., 0.4); self.g.rr(b, 12., 0xf4202338); for (k, (t, _)) in it.iter().enumerate() { self.g.text(t, r(b.right() - z * (k + 1) as f32, b.y, z, b.h), 0, 14., false, Al::Center, false, 0xffffffff) } return; }
        let over = b.has(self.i.x, self.i.y); if self.i.press { if over { self.bar = Some((f, q, true)); self.i.press = false } else { self.bar = None } } else if self.i.release && on { self.i.release = false; self.i.down = false; self.active = 0; if over { let k = ((b.right() - self.i.x) / z) as usize; self.i.keys.push((it[k.min(3)].1, true, false)); if k != 3 { self.bar = None } } } if on && self.i.release { self.bar = Some((f, q, false)) } }
    pub fn swiping(&self) -> bool { self.active == SWIPE }
    /// Is input allowed for the main layer (no menu is open)?
    pub fn free(&self) -> bool { self.menu.is_none() }
    pub fn end(&mut self) {
        self.draw_menu(); self.edit_bar(true); let used = self.tip.take();
        if let Some((s, q)) = used { let i = id(&s, q.x as usize); if self.tip_t.0 != i { self.tip_t = (i, 0.) } self.tip_t.1 += self.dt; if self.tip_t.1 < if self.i.touch { 0. } else { 0.45 } { self.anim_on = true } else { let (w, _) = self.g.measure(&s, 0, 12.5, false, 10000.); let w = w + 22.; let x = (q.cx() - w / 2.).clamp(6., (self.w - w - 6.).max(6.)); let y = if q.bottom() + 36. > self.h { q.y - 34. } else { q.bottom() + 6. }; self.g.shadow(r(x, y, w, 27.), 9., 2., 0.35); self.g.rr(r(x, y, w, 27.), 7., 0xf0212438); self.g.text(&s, r(x, y, w, 27.), 0, 12.5, false, Al::Center, false, 0xffffffff) } } else { self.tip_t = (0, 0.) }
        let mut y = self.h - self.toast_y; let dt = self.dt; let mut k = 0; while k < self.toasts.len() { self.toasts[k].2 -= dt; if self.toasts[k].2 <= 0. { self.toasts.remove(k); } else { k += 1 } }
        for (s, kind, t) in self.toasts.clone().into_iter().rev() { self.anim_on = true; let a = (t * 3.).min(1.).min(((if kind == 1 { 7. } else { 4.5 }) - t) * 5. + 0.05).clamp(0., 1.); let mw = (self.w - 120.).min(620.); let (w, h) = self.g.measure(&s, 0, 14., false, mw); let (bw, bh) = (w + 66., h + 24.); y -= bh; let q = r(self.w / 2. - bw / 2., y + (1. - a) * 18., bw, bh); self.g.shadow(q, 20., 6., 0.35 * a); self.g.rr(q, 14., alpha(0xf4202338, a)); self.g.icon(if kind == 1 { "warning-circle" } else { "check-circle" }, q.right() - 36., q.cy() - 11., 22., alpha(if kind == 1 { 0xffff8a96 } else { 0xff7fe0b8 }, a), 1); self.g.text(&s, r(q.x + 18., q.y, w + 4., bh), 0, 14., false, Al::Right, true, alpha(0xffffffff, a)); y -= 10.; }
        if self.i.down && self.i.touch && matches!(self.sw.st, 1 | 2) { if self.grab { self.sw.st = 4 } else { self.sw.st = 3; self.active = SWIPE } } if self.i.release || self.i.cancel || (!self.i.down && self.active == SWIPE) { self.active = 0; self.grab = false } self.i.clear();
    }
    pub fn toast(&mut self, s: impl Into<String>, bad: bool) { let s = s.into(); if self.toasts.last().is_some_and(|t| t.0 == s) { return; } if self.toasts.len() > 3 { self.toasts.remove(0); } self.toasts.push((s, bad as u8, if bad { 7. } else { 4.5 })) }
    pub fn hit(&self, q: R) -> bool { self.on && q.has(self.i.x, self.i.y) && self.clip.last().is_none_or(|c| c.has(self.i.x, self.i.y)) }
    pub fn visible(&self, q: R) -> bool { self.clip.last().is_none_or(|c| { let a = c.and(&q); a.w > 0. && a.h > 0. }) }
    pub fn push(&mut self, q: R) { let q2 = self.clip.last().map(|c| c.and(&q)).unwrap_or(q); self.clip.push(q2); self.g.push(q2) }
    pub fn pop(&mut self) { self.clip.pop(); self.g.pop() }
    pub fn anim(&mut self, i: u64, to: f32, speed: f32) -> f32 { let v = self.an.entry(i).or_insert(to); let d = to - *v; if d.abs() < 0.004 { *v = to } else { *v += d * (1. - (-speed * self.dt).exp()); self.anim_on = true } *v }
    pub fn set_anim(&mut self, i: u64, v: f32) { self.an.insert(i, v); }
    /// (hovered, held, clicked)
    pub fn press(&mut self, i: u64, q: R) -> (bool, bool, bool) { let h = self.hit(q); if h && self.i.press { self.active = i } let held = self.active == i; let c = held && self.i.release && h; if h && (held || self.active == 0) { self.cursor = 1 } (h && (self.active == 0 || held), held && self.i.down, c) }
    pub fn tipf(&mut self, q: R, s: &str) { if !s.is_empty() && ((self.hit(q) && !self.i.down && !self.i.touch) || (self.on && !self.grab && self.held_long(q))) { self.tip = Some((say(s).into_owned(), q)) } }

    pub fn txt(&mut self, s: &str, q: R, size: f32, bold: bool, al: Al, c: u32) { self.g.text(s, q, 0, size, bold, al, false, c) }
    pub fn para(&mut self, s: &str, x: f32, y: f32, w: f32, size: f32, c: u32) -> f32 { let (_, h) = self.g.measure(s, 0, size, false, w); self.g.text(s, r(x, y, w, h + 1.), 0, size, false, Al::Right, true, c); h }
    pub fn tw(&mut self, s: &str, size: f32, bold: bool) -> f32 { self.g.measure(s, 0, size, bold, 100000.).0 }
    pub fn card(&mut self, q: R, rad: f32) { self.g.shadow(q, 18., 5., 0.10); self.g.rr(q, rad, self.p.card); if self.p.bg < 0xff555555 { self.g.rr_line(q, rad, self.p.line, 1.) } }
    pub fn btn(&mut self, i: u64, q: R, icon: &'static str, s: &str, k: Bk) -> bool {
        let (h, held, c) = self.press(i, q); let a = self.anim(i, h as u8 as f32, 14.); let o = if held { 1. } else { 0. }; let q2 = q.off(0., o - a); let p = self.p; let rad = (q.h * 0.3).min(13.);
        let fg = match k { Bk::Primary => { self.g.shadow(q2, 12., 5., 0.16 + 0.16 * a); self.g.grad(q2, rad, mixc(p.ac2, 0xffffffff, a * 0.1), p.ac, true); 0xffffffff } Bk::Gold => { self.g.shadow(q2, 12., 5., 0.14 + 0.16 * a); self.g.grad(q2, rad, mixc(0xffecc77c, 0xffffffff, a * 0.2), 0xffcf9c40, true); 0xff33250b } Bk::Soft => { self.g.rr(q2, rad, mixc(p.soft, p.ac, a * 0.12)); p.ac } Bk::Ghost => { self.g.rr(q2, rad, mixc(p.card, p.hover, a)); self.g.rr_line(q2, rad, mixc(p.line, p.sub, a * 0.4), 1.); p.ink } Bk::Danger => { self.g.rr(q2, rad, alpha(p.bad, 0.1 + a * 0.12)); p.bad } };
        let sz = if q.h < 34. { 13. } else { 14.5 }; if s.is_empty() { let z = q.h * 0.5; self.g.icon(icon, q2.cx() - z / 2., q2.cy() - z / 2., z, fg, 0); return c; }
        if icon.is_empty() { self.txt(s, q2, sz, true, Al::Center, fg) } else { let z = sz * 1.4; let tw = self.tw(s, sz, true).min(q.w - z - 16.); let x = q2.cx() + (tw + z + 8.) / 2.; self.g.icon(icon, x - z, q2.cy() - z / 2., z, fg, 0); self.txt(s, r(x - z - 8. - tw - 2., q2.y, tw + 2., q2.h), sz, true, Al::Right, fg) } c
    }
    pub fn ibtn(&mut self, i: u64, q: R, icon: &'static str, tip: &str, on: bool) -> bool { let (h, _, c) = self.press(i, q); let a = self.anim(i, h as u8 as f32, 14.); let b = self.anim(i ^ 2, on as u8 as f32, 14.); let p = self.p; self.g.rr(q, q.w.min(q.h) * 0.28, mixc(alpha(p.hover, a), p.soft, b)); let z = q.h * 0.56; self.g.icon(icon, q.cx() - z / 2., q.cy() - z / 2., z, mixc(p.ink, p.ac, b.max(a * 0.6)), on as u8); self.tipf(q, tip); c }
    pub fn chip(&mut self, i: u64, q: R, s: &str, on: bool) -> bool { let (h, _, c) = self.press(i, q); let a = self.anim(i, h as u8 as f32, 14.); let b = self.anim(i ^ 2, on as u8 as f32, 12.); let p = self.p; self.g.rr(q, q.h / 2., mixc(mixc(p.card, p.hover, a), p.ac, b)); self.g.rr_line(q, q.h / 2., mixc(p.line, p.ac, b), 1.); self.txt(s, q, 13., b > 0.5, Al::Center, mixc(p.ink, 0xffffffff, b)); c }
    /// Lays chips from right to left, wrapping; returns the used height.
    pub fn chips(&mut self, name: &str, x: f32, y: f32, w: f32, items: &[String], sel: usize, out: &mut Option<usize>) -> f32 { let (mut cx, mut cy) = (x + w, y); for (k, s) in items.iter().enumerate() { let cw = self.tw(s, 13., true) + 28.; if cx - cw < x && cx < x + w { cx = x + w; cy += 38. } if self.chip(id(name, k), r(cx - cw, cy, cw, 31.), s, k == sel) { *out = Some(k) } cx -= cw + 7. } cy - y + 31. }
    pub fn toggle(&mut self, i: u64, q: R, s: &str, v: &mut bool) -> bool { let (_, _, c) = self.press(i, q); if c { *v = !*v } let a = self.anim(i, *v as u8 as f32, 14.); let p = self.p; let k = r(q.right() - 42., q.cy() - 12., 42., 24.); self.g.rr(k, 12., mixc(mixc(p.line, p.sub, 0.35), p.ac, a)); let x = k.right() - 12. - a * 18.; self.g.circle(x, k.cy() + 0.8, 9.2, 0x28000000); self.g.circle(x, k.cy(), 9., 0xffffffff); self.g.text(s, r(q.x, q.y, q.w - 54., q.h), 0, 14., false, Al::Right, true, p.ink); c }
    /// Horizontal slider; the value grows to the left. Returns true while it changes.
    pub fn slider(&mut self, i: u64, q: R, v: &mut f32, lo: f32, hi: f32) -> bool { let (h, held, _) = self.press(i, q); let p = self.p; let (x0, x1) = (q.x + 9., q.right() - 9.); let mut ch = false; let touch = self.i.touch; if held && touch && self.sw.st == 2 { self.grab = true } if held && (!touch || self.grab) || (touch && self.active == i && self.i.release && h) { let n = lo + (hi - lo) * ((x1 - self.i.x) / (x1 - x0)).clamp(0., 1.); if (n - *v).abs() > 1e-5 { *v = n; ch = true } } let a = self.anim(i, (h || held) as u8 as f32, 14.); let t = ((*v - lo) / (hi - lo)).clamp(0., 1.); let x = x1 - (x1 - x0) * t; self.g.rr(r(x0, q.cy() - 2.5, x1 - x0, 5.), 2.5, p.line); self.g.rr(r(x, q.cy() - 2.5, x1 - x, 5.), 2.5, p.ac); self.g.circle(x, q.cy() + 1., 8.5 + a, 0x30000000); self.g.circle(x, q.cy(), 8. + a, 0xffffffff); self.g.circle(x, q.cy(), 4. + a, p.ac); ch }
    pub fn combo(&mut self, i: u64, q: R, items: &[String], sel: &mut usize) -> bool {
        let (h, _, c) = self.press(i, q); let a = self.anim(i, h as u8 as f32, 14.); let p = self.p; self.g.rr(q, 10., p.field); self.g.rr_line(q, 10., mixc(p.line, p.ac, a * 0.6), 1.); self.g.icon("caret-down", q.x + 11., q.cy() - 7., 14., p.sub, 0); self.txt(items.get(*sel).map(|s| s.as_str()).unwrap_or("—"), r(q.x + 30., q.y, q.w - 43., q.h), 14., false, Al::Right, p.ink);
        if c && !items.is_empty() { self.menu = Some(Menu { id: i, at: q, items: items.to_vec(), sel: *sel, scroll: (*sel as f32 - 4.).max(0.) * 34., age: 0. }) } if let Some((m, k)) = self.menu_res { if m == i { self.menu_res = None; if k != *sel { *sel = k; return true; } } } false }
    fn draw_menu(&mut self) {
        let Some(mut m) = self.menu.take() else { return }; self.on = true; self.clip.clear(); m.age += self.dt; let a = (m.age * 9.).min(1.); if a < 1. { self.anim_on = true } let n = m.items.len(); let hh = (n as f32 * 34. + 12.).min(360.).min(self.h - 20.); let mut y = m.at.bottom() + 5.; if y + hh > self.h - 6. { y = (m.at.y - hh - 5.).max(6.) } let q = r(m.at.x, y - (1. - a) * 6., m.at.w.max(130.), hh); let p = self.p;
        self.g.shadow(q, 22., 8., 0.25 * a); self.g.rr(q, 12., p.card); self.g.rr_line(q, 12., p.line, 1.); let max = (n as f32 * 34. + 12. - hh).max(0.); if self.hit(q) { m.scroll = (m.scroll - self.i.wheel * 60.).clamp(0., max) } if let Some((d, _)) = self.swipe(m.id, q) { m.scroll = (m.scroll - d.1).clamp(0., max) } m.scroll = m.scroll.min(max); self.push(q.inset(3.)); let mut pick = None;
        for (k, s) in m.items.iter().enumerate() { let t = r(q.x + 6., q.y + 6. + k as f32 * 34. - m.scroll, q.w - 12., 33.); if !self.visible(t) { continue; } let h = self.hit(t); if h || k == m.sel { self.g.rr(t, 8., if h { p.soft } else { p.hover }) } if h { self.cursor = 1; if self.i.release && m.age > 0.05 && !self.swiping() { pick = Some(k) } } self.txt(s, r(t.x + 10., t.y, t.w - 20., t.h), 14., k == m.sel, Al::Right, if k == m.sel { p.ac } else { p.ink }) } self.pop();
        if let Some(k) = pick { self.menu_res = Some((m.id, k)); self.anim_on = true; self.active = 0; return; } if (self.i.press && !q.has(self.i.x, self.i.y)) || self.i.key(27) { self.key_used = true; self.active = 0; return; } if self.i.release && !self.swiping() { self.active = 0 } self.menu = Some(m);
    }
    /// Smooth scrolling area. Returns the current offset; the caller clips and draws content.
    pub fn scroll(&mut self, i: u64, q: R, content: f32) -> f32 {
        let max = (content - q.h).max(0.); let (mut cur, mut to) = *self.sc.entry(i).or_insert((0., 0.)); if self.hit(q) && self.i.wheel != 0. { to -= self.i.wheel * 110.; self.i.wheel = 0. }
        if max > 0. { if let Some((d, up)) = self.swipe(i, q) { to -= d.1; cur = to; if up && self.sw.v.1.abs() > 60. { self.sw.fling.insert(i, self.sw.v.1); } } } if let Some(v) = self.sw.fling.get_mut(&i) { let d = *v * self.dt; *v *= (-3.2 * self.dt).exp(); let end = v.abs() < 25. || to <= 0. && *v > 0. || to >= max && *v < 0.; to -= d; cur = to; if end { self.sw.fling.remove(&i); } self.anim_on = true }
        let bar = r(q.x + 2., q.y + 3., 10., q.h - 6.); if max > 0. { let bh = (q.h * q.h / content).max(36.); let by = |c: f32| bar.y + (bar.h - bh) * c / max; let k = i ^ 0x55; let (h, held, _) = if self.i.touch { (false, false, false) } else { self.press(k, bar) }; if held { to = ((self.i.y - bar.y - bh / 2.) / (bar.h - bh)).clamp(0., 1.) * max; cur = to } let a = self.anim(k, (h || held) as u8 as f32, 12.); let w = 5. + a * 3.; self.g.rr(r(bar.x, by(cur.clamp(0., max)), w, bh), w / 2., alpha(self.p.sub, 0.35 + a * 0.3)) }
        to = to.clamp(0., max); if (to - cur).abs() < 0.4 { cur = to } else { cur += (to - cur) * (1. - (-16. * self.dt).exp()); self.anim_on = true } cur = cur.clamp(0., max); self.sc.insert(i, (cur, to)); cur
    }
    pub fn scroll_to(&mut self, i: u64, y: f32) { let c = self.sc.entry(i).or_insert((0., 0.)); c.1 = y } pub fn scroll_get(&self, i: u64) -> f32 { self.sc.get(&i).map(|c| c.1).unwrap_or(0.) }
    pub fn progress(&mut self, q: R, t: f32) { self.g.rr(q, q.h / 2., self.p.line); if t > 0. { self.g.grad(r(q.right() - q.w * t.clamp(0.02, 1.), q.y, q.w * t.clamp(0.02, 1.), q.h), q.h / 2., self.p.ac2, self.p.ac, true) } }
    pub fn spinner(&mut self, x: f32, y: f32, rad: f32, c: u32) { self.anim_on = true; let a = (self.t * 5.) as f32; self.g.ring(x, y, rad, alpha(c, 0.18), rad * 0.2); self.g.arc(x, y, rad, a, a + 1.8, c, rad * 0.2) }
    pub fn field_bg(&mut self, q: R, f: f32) { let p = self.p; self.g.rr(q, 11., p.field); self.g.rr_line(q, 11., mixc(p.line, p.ac, f), 1. + f * 0.6) }

    /// Text field. `mode`: 0 single line, 1 multi line, 2 password. Returns true when the text changed.
    pub fn edit(&mut self, i: u64, q: R, s: &mut String, hint: &str, mode: u8, size: f32) -> bool {
        let h = self.hit(q); if h { self.cursor = 2 } let mut u: Vec<u16> = s.encode_utf16().collect(); let multi = mode == 1; let pad = 13.; let inner = r(q.x + pad, q.y + if multi { 9. } else { 0. }, q.w - 2. * pad, q.h - if multi { 18. } else { 0. });
        let touch = self.i.touch; if touch && h && self.i.press { self.active = i } if h && (if touch { self.i.release && self.active == i } else { self.i.press }) && self.focus != i { self.focus = i; self.ed = Ed { caret: u.len(), anchor: u.len(), ..Ed::default() } } let foc = self.focus == i; if foc && self.focus0 == i && !h && self.on && (if touch { self.i.release && !self.swiping() } else { self.i.press }) { self.focus = 0 } let foc = foc && self.focus == i; if foc { self.secret = mode == 2 } if touch && h && self.i.long { if self.focus != i { self.focus = i; self.ed = Ed { caret: u.len(), anchor: u.len(), ..Ed::default() } } self.bar = Some((i, q, false)) } let f = self.anim(i, foc as u8 as f32, 14.); self.field_bg(q, f);
        let shown = if mode == 2 { "•".repeat(u.len()) } else { s.clone() }; let al = if mode == 2 { Al::Left } else { Al::Right }; let mk = |g: &mut Gfx, t: &str| { g.layout(t, 0, size, false, al, multi, inner.w, if multi { 100000. } else { inner.h }).map(|l| lay_edit(l, multi)) };
        let Some(mut l) = mk(&mut self.g, &shown) else { return false }; let mut ch = false;
        let nl: Vec<usize> = s.encode_utf16().enumerate().filter(|c| c.1 == 10 || c.1 == 13).map(|c| c.0).collect();
        let pos = |l: &Lay, c: usize| { let after = c > 0 && !nl.contains(&(c - 1)); let (x, y, h) = lay_caret(l, if after { c - 1 } else { c }, after); (x, y, h.max(size * 1.2)) };
        let hit = lay_hit;
        if foc && self.on {
            self.ed.blink = 0.; let n = u.len(); self.ed.caret = self.ed.caret.min(n); self.ed.anchor = self.ed.anchor.min(n); let sy = if multi { self.ed.scroll } else { 0. };
            if h && self.i.press { self.active = i; let c = hit(&l, self.i.x - inner.x, self.i.y - inner.y + sy).min(n); if self.i.dbl { self.ed.anchor = 0; self.ed.caret = n } else { self.ed.caret = c; if !self.i.shift { self.ed.anchor = c } } } else if self.active == i && self.i.down && !self.i.dbl && (!touch || self.held_long(q)) { if touch { self.grab = true } self.ed.caret = hit(&l, self.i.x - inner.x, self.i.y - inner.y + sy).min(n) }
            let keys = std::mem::take(&mut self.i.keys); let mut rest = vec![]; let snap = u.clone(); let sel = |e: &Ed| (e.caret.min(e.anchor), e.caret.max(e.anchor)); let del = |u: &mut Vec<u16>, e: &mut Ed| { let (a, b) = sel(e); if a < b { u.drain(a..b); e.caret = a; e.anchor = a; true } else { false } }; let step = |u: &[u16], c: usize, d: i32| { let mut c = c as i32 + d; if c > 0 && (c as usize) < u.len() && (0xdc00..0xe000).contains(&u[c as usize]) { c += d } c.clamp(0, u.len() as i32) as usize };
            for (k, ctrl, shift) in keys { let mut mv = None; match k {
                0x25 | 0x27 => { let d = if k == 0x25 { 1 } else { -1 }; let d = if mode == 2 { -d } else { d }; let mut c = step(&u, self.ed.caret, d); if ctrl { while c > 0 && c < u.len() && u[c.min(u.len() - 1)] != 32 { c = step(&u, c, d) } } mv = Some(c) }
                0x26 | 0x28 if multi => { let (x, y, hh) = pos(&l, self.ed.caret); let ny = if k == 0x26 { y - hh * 0.5 } else { y + hh * 1.5 }; mv = Some(if ny < 0. { 0 } else { hit(&l, x, ny).min(u.len()) }) }
                0x24 => mv = Some(0), 0x23 => mv = Some(u.len()),
                8 => { if !del(&mut u, &mut self.ed) && self.ed.caret > 0 { let a = step(&u, self.ed.caret, -1); u.drain(a..self.ed.caret); self.ed.caret = a; self.ed.anchor = a } ch = true } 0x2e => { if !del(&mut u, &mut self.ed) && self.ed.caret < u.len() { let b = step(&u, self.ed.caret, 1); u.drain(self.ed.caret..b); } ch = true }
                0x41 if ctrl => { self.ed.anchor = 0; self.ed.caret = u.len() } 0x5a if ctrl => { if let Some(p) = self.ed.undo.pop() { u = p; self.ed.caret = u.len(); self.ed.anchor = u.len(); s.clear(); s.push_str(&String::from_utf16_lossy(&u)); ch = true; rest.clear(); self.anim_on = true; if let Some(x) = mk(&mut self.g, s) { l = x } } }
                0x43 | 0x58 if ctrl && mode != 2 => { let (a, b) = sel(&self.ed); if a < b { if let Some(cb) = self.clipboard { cb(Some(&String::from_utf16_lossy(&u[a..b]))); } if k == 0x58 { del(&mut u, &mut self.ed); ch = true } } }
                0x56 if ctrl => if let Some(t) = self.clipboard.and_then(|c| c(None)) { let t: Vec<u16> = t.chars().filter(|c| *c != '\r' && (multi || *c != '\n')).collect::<String>().encode_utf16().collect(); del(&mut u, &mut self.ed); let c = self.ed.caret; let tl = t.len(); u.splice(c..c, t); self.ed.caret = c + tl; self.ed.anchor = self.ed.caret; ch = true },
                0x0d => { if multi { del(&mut u, &mut self.ed); u.insert(self.ed.caret, 10); self.ed.caret += 1; self.ed.anchor = self.ed.caret; ch = true } else { self.focus = 0; rest.push((k, ctrl, shift)) } } 0x1b => self.focus = 0, 9 => rest.push((k, ctrl, shift)), _ => {} }
                if let Some(c) = mv { self.ed.caret = c; if !shift { self.ed.anchor = c } } }
            self.i.keys = rest; self.key_used = true; let chars = std::mem::take(&mut self.i.chars); if !self.i.ctrl || self.i.alt { for c in chars { if c >= 32 && c != 127 { del(&mut u, &mut self.ed); u.insert(self.ed.caret, c); self.ed.caret += 1; self.ed.anchor = self.ed.caret; ch = true } } }
            if ch { *s = String::from_utf16_lossy(&u); if snap != u { if self.ed.undo.len() > 100 { self.ed.undo.remove(0); } self.ed.undo.push(snap) } let t = if mode == 2 { "•".repeat(u.len()) } else { s.clone() }; if let Some(x) = mk(&mut self.g, &t) { l = x } }
        }
        let foc = self.focus == i; self.push(q.inset(2.)); let mut sy = 0.; if multi && foc { let (_, y, hh) = pos(&l, self.ed.caret); let mh = lay_size(&l).1; if self.active != i { if y < self.ed.scroll { self.ed.scroll = y } if y + hh > self.ed.scroll + inner.h { self.ed.scroll = y + hh - inner.h } } if h { self.ed.scroll -= self.i.wheel * 60.; self.i.wheel = 0. } self.ed.scroll = self.ed.scroll.clamp(0., (mh - inner.h).max(0.)); sy = self.ed.scroll }
        if s.is_empty() { let c = alpha(self.p.sub, 0.75); if multi { self.para(hint, inner.x, inner.y, inner.w, size, c); } else { self.txt(hint, inner, size, false, Al::Right, c) } }
        if foc { let (a, b) = (self.ed.caret.min(self.ed.anchor), self.ed.caret.max(self.ed.anchor)); if a < b { for m in lay_rects(&l, a, b) { self.g.rect(m.off(inner.x, inner.y - sy), alpha(self.p.ac, 0.25)) } } }
        self.g.draw_layout(&l, inner.x, inner.y - sy, self.p.ink); if foc && (self.t * 1.9) as i64 % 2 == 0 { let (x, y, hh) = if s.is_empty() { let hh = size * 1.35; (if mode == 2 { 0. } else { inner.w }, if multi { 0. } else { (inner.h - hh) / 2. }, hh) } else { pos(&l, self.ed.caret) }; self.g.rect(r(inner.x + x - 0.8, inner.y + y - sy, 1.6, hh), self.p.ac) } self.pop(); ch
    }
}
