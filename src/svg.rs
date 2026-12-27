//! SVG path data -> absolute move / line / cubic commands.
pub enum Cmd { M([f32; 2]), L([f32; 2]), C([f32; 2], [f32; 2], [f32; 2]), Z }
struct S<'a> { b: &'a [u8], i: usize }
impl S<'_> {
    fn skip(&mut self) { while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b',' | b'\n' | b'\t') { self.i += 1 } }
    fn more(&mut self) -> bool { self.skip(); self.i < self.b.len() && !self.b[self.i].is_ascii_alphabetic() }
    fn num(&mut self) -> f32 { self.skip(); let s = self.i; let mut dot = false; while self.i < self.b.len() { let c = self.b[self.i]; if (c == b'-' || c == b'+') && self.i > s && !matches!(self.b[self.i - 1], b'e' | b'E') { break; } if c == b'.' { if dot { break; } dot = true } else if !matches!(c, b'0'..=b'9' | b'-' | b'+' | b'e' | b'E') { break; } self.i += 1 } if s == self.i { self.i += 1; return 0.; } std::str::from_utf8(&self.b[s..self.i]).ok().and_then(|x| x.parse().ok()).unwrap_or(0.) }
    fn flag(&mut self) -> bool { self.skip(); let v = self.b.get(self.i) == Some(&b'1'); self.i += 1; v }
}
pub fn parse(d: &str) -> Vec<Cmd> {
    let mut s = S { b: d.as_bytes(), i: 0 }; let mut o = vec![]; let (mut x, mut y, mut sx, mut sy) = (0f32, 0f32, 0f32, 0f32); let (mut cx, mut cy) = (0f32, 0f32); let mut prev = b' ';
    loop {
        s.skip(); if s.i >= s.b.len() { break; } let c = s.b[s.i]; s.i += 1; if !c.is_ascii_alphabetic() { continue; } let rel = c.is_ascii_lowercase(); let u = c.to_ascii_uppercase(); let mut first = true;
        if u == b'Z' { o.push(Cmd::Z); x = sx; y = sy; prev = u; continue; }
        while s.more() {
            let (bx, by) = if rel { (x, y) } else { (0., 0.) };
            match u {
                b'M' => { x = bx + s.num(); y = by + s.num(); if first { o.push(Cmd::M([x, y])); sx = x; sy = y } else { o.push(Cmd::L([x, y])) } }
                b'L' => { x = bx + s.num(); y = by + s.num(); o.push(Cmd::L([x, y])) } b'H' => { x = bx + s.num(); o.push(Cmd::L([x, y])) } b'V' => { y = by + s.num(); o.push(Cmd::L([x, y])) }
                b'C' | b'S' => { let a = if u == b'C' { [bx + s.num(), by + s.num()] } else if matches!(prev, b'C' | b'S') { [2. * x - cx, 2. * y - cy] } else { [x, y] }; let b = [bx + s.num(), by + s.num()]; x = bx + s.num(); y = by + s.num(); cx = b[0]; cy = b[1]; o.push(Cmd::C(a, b, [x, y])) }
                b'Q' | b'T' => { let q = if u == b'Q' { [bx + s.num(), by + s.num()] } else if matches!(prev, b'Q' | b'T') { [2. * x - cx, 2. * y - cy] } else { [x, y] }; let e = [bx + s.num(), by + s.num()]; o.push(Cmd::C([x + (q[0] - x) * 2. / 3., y + (q[1] - y) * 2. / 3.], [e[0] + (q[0] - e[0]) * 2. / 3., e[1] + (q[1] - e[1]) * 2. / 3.], e)); x = e[0]; y = e[1]; cx = q[0]; cy = q[1] }
                b'A' => { let (rx, ry, ph) = (s.num(), s.num(), s.num()); let (la, sw) = (s.flag(), s.flag()); let e = [bx + s.num(), by + s.num()]; arc(&mut o, [x, y], rx, ry, ph, la, sw, e); x = e[0]; y = e[1] }
                _ => { s.num(); }
            }
            prev = u; first = false;
        }
    }
    o
}
#[allow(clippy::too_many_arguments)]
fn arc(o: &mut Vec<Cmd>, p: [f32; 2], rx: f32, ry: f32, ph: f32, la: bool, sw: bool, e: [f32; 2]) {
    let (mut rx, mut ry) = (rx.abs(), ry.abs()); if rx < 1e-5 || ry < 1e-5 || p == e { o.push(Cmd::L(e)); return; }
    let (s, c) = ph.to_radians().sin_cos(); let (dx, dy) = ((p[0] - e[0]) / 2., (p[1] - e[1]) / 2.); let (x1, y1) = (c * dx + s * dy, -s * dx + c * dy);
    let l = (x1 / rx).powi(2) + (y1 / ry).powi(2); if l > 1. { rx *= l.sqrt(); ry *= l.sqrt() }
    let n = (rx * ry).powi(2) - (rx * y1).powi(2) - (ry * x1).powi(2); let k = (n.max(0.) / ((rx * y1).powi(2) + (ry * x1).powi(2))).sqrt() * if la == sw { -1. } else { 1. };
    let (cx1, cy1) = (k * rx * y1 / ry, -k * ry * x1 / rx); let (cx, cy) = (c * cx1 - s * cy1 + (p[0] + e[0]) / 2., s * cx1 + c * cy1 + (p[1] + e[1]) / 2.);
    let a0 = ((y1 - cy1) / ry).atan2((x1 - cx1) / rx); let a1 = ((-y1 - cy1) / ry).atan2((-x1 - cx1) / rx); let mut d = a1 - a0; let t = std::f32::consts::TAU; if sw && d < 0. { d += t } if !sw && d > 0. { d -= t }
    let m = (d.abs() / 1.5708).ceil().max(1.) as i32; let st = d / m as f32; let q = 4. / 3. * (st / 4.).tan(); let f = |a: f32, b: f32| [cx + c * rx * a - s * ry * b, cy + s * rx * a + c * ry * b];
    for i in 0..m { let (a, b) = (a0 + st * i as f32, a0 + st * (i + 1) as f32); let ((sa, ca), (sb, cb)) = (a.sin_cos(), b.sin_cos()); o.push(Cmd::C(f(ca - q * sa, sa + q * ca), f(cb + q * sb, sb - q * cb), if i == m - 1 { e } else { f(cb, sb) })) }
}
