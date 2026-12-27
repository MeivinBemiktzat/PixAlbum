//! Procedural page backgrounds, resolution independent (coordinates in millimetres).
#[derive(Clone, Debug, PartialEq)]
pub struct Bg { pub kind: u8, pub c: [u32; 3], pub seed: u32, pub photo: i32 }
pub fn hash(mut x: u32) -> f32 { x = x.wrapping_mul(0x9E3779B1) ^ 0x5bd1e995; x ^= x >> 15; x = x.wrapping_mul(0x85EBCA6B); x ^= x >> 13; x = x.wrapping_mul(0xC2B2AE35); x ^= x >> 16; (x & 0xffffff) as f32 / 16777216.0 }
type C = [f32; 3];
fn rgb(c: u32) -> C { [((c >> 16) & 255) as f32, ((c >> 8) & 255) as f32, (c & 255) as f32] }
fn mix(a: C, b: C, t: f32) -> C { let t = t.clamp(0.0, 1.0); [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t] }
fn mul(a: C, k: f32) -> C { [a[0] * k, a[1] * k, a[2] * k] }
fn h2(x: i32, y: i32, s: u32) -> f32 { hash((x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263) ^ s.wrapping_mul(2246822519)) }
fn noise(x: f32, y: f32, s: u32) -> f32 { let (xi, yi) = (x.floor(), y.floor()); let (fx, fy) = (x - xi, y - yi); let (u, v) = (fx * fx * (3. - 2. * fx), fy * fy * (3. - 2. * fy)); let (i, j) = (xi as i32, yi as i32); let a = h2(i, j, s); let b = h2(i + 1, j, s); let c = h2(i, j + 1, s); let d = h2(i + 1, j + 1, s); (a + (b - a) * u) * (1. - v) + (c + (d - c) * u) * v }
fn fbm(x: f32, y: f32, s: u32, o: u32) -> f32 { let (mut a, mut f, mut r, mut n) = (0.5, 1.0, 0.0, 0.0); for i in 0..o { r += noise(x * f, y * f, s + i) * a; n += a; a *= 0.5; f *= 2.03 } r / n }
fn ss(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) }
fn line(d: f32, w: f32, aa: f32) -> f32 { (0.5 + (w / 2.0 - d.abs()) / aa).clamp(0.0, 1.0) }
struct Prim { x: f32, y: f32, a: f32, b: f32, r: f32, k: u8, c: C, o: f32 }
impl Prim {
    fn cov(&self, px: f32, py: f32, aa: f32) -> f32 {
        let (dx, dy) = (px - self.x, py - self.y); let (s, c) = self.r.sin_cos(); let (u, v) = (dx * c + dy * s, -dx * s + dy * c);
        let d = match self.k {
            0 => { let q = ((u / self.a).powi(2) + (v / self.b).powi(2)).sqrt(); (q - 1.0) * self.a.min(self.b) }
            1 => { let (p, q) = (u.abs() - self.a, v.abs() - self.b); p.max(q) }
            // leaf: pointed at both ends, slightly fuller near the stem
            2 => { let t = u / self.a; if t.abs() >= 1.0 { 1e3 } else { v.abs() - self.b * (1.0 - t * t).powf(0.8) * (1.0 - 0.25 * t) } }
            3 => { let q = (u * u + v * v).sqrt(); let g = 1.0 - ss(0.0, self.a, q); return g * g; }
            4 => { let ang = v.atan2(u); let q = (u * u + v * v).sqrt(); q - self.a * (0.45 + 0.55 * (0.5 + 0.5 * (ang * 5.0).cos()).powf(1.5)) }
            _ => { let q = (u * u + v * v).sqrt(); (q - self.a).abs() - self.b }
        };
        (0.5 - d / aa).clamp(0.0, 1.0)
    }
}
fn sprig(v: &mut Vec<Prim>, x: f32, y: f32, ang: f32, len: f32, c1: C, c2: C, s: u32) {
    let n = (len / 7.0) as i32; let bend = (hash(s) - 0.5) * 0.9; let (mut px, mut py, mut a) = (x, y, ang); let st = len / n as f32;
    for i in 0..n {
        let t = i as f32 / n as f32; a += bend / n as f32; let (nx, ny) = (px + a.cos() * st, py + a.sin() * st);
        v.push(Prim { x: (px + nx) / 2., y: (py + ny) / 2., a: st / 2. + 0.3, b: 0.28 * (1.2 - t), r: a, k: 1, c: mul(c2, 0.9), o: 0.9 });
        let l = (len * 0.16).clamp(5.0, 15.0) * (1.1 - t * 0.6);
        for sd in [-1.0f32, 1.0] { let q = a + sd * (0.75 + 0.2 * hash(s + i as u32 * 3)); let m = hash(s + i as u32 * 5 + (sd > 0.) as u32); let cc = mix(c1, c2, m);
            v.push(Prim { x: nx + q.cos() * l, y: ny + q.sin() * l, a: l, b: l * 0.36, r: q, k: 2, c: cc, o: 0.92 }); v.push(Prim { x: nx + q.cos() * l, y: ny + q.sin() * l, a: l * 0.8, b: 0.12, r: q, k: 1, c: mix(cc, [255.; 3], 0.45), o: 0.7 }) }
        px = nx; py = ny;
    }
    v.push(Prim { x: px + a.cos() * 5., y: py + a.sin() * 5., a: 6., b: 2.2, r: a, k: 2, c: c1, o: 0.92 });
}
fn bloom(v: &mut Vec<Prim>, x: f32, y: f32, r: f32, c: C, s: u32) {
    for (ring, n) in [(1.0f32, 8), (0.72, 7), (0.46, 6)] { for i in 0..n { let a = i as f32 / n as f32 * std::f32::consts::TAU + hash(s) * 6. + ring * 2.; let k = 0.55 * r * ring; let cc = mix(mix(c, [255.; 3], 0.45 * (ring - 0.3)), mul(c, 0.82), hash(s + i + ring.to_bits()) * 0.4); v.push(Prim { x: x + a.cos() * k, y: y + a.sin() * k, a: 0.55 * r * ring, b: 0.33 * r * ring, r: a, k: 0, c: cc, o: 0.95 }) } }
    v.push(Prim { x, y, a: r * 0.16, b: r * 0.16, r: 0., k: 0, c: [232., 190., 92.], o: 1. });
}
fn prims(bg: &Bg, w: f32, h: f32) -> Vec<Prim> {
    let (c1, c2, c3) = (rgb(bg.c[0]), rgb(bg.c[1]), rgb(bg.c[2])); let s = bg.seed.wrapping_mul(977); let r = |i: u32| hash(s.wrapping_add(i)); let mut v = vec![]; let area = w * h;
    let pal = [c2, c3, mix(c2, c3, 0.5), mix(c2, [255.; 3], 0.45), mix(c3, [255.; 3], 0.4)];
    match bg.kind {
        7 => for i in 0..(area / 520.0) as u32 { let e = i * 9; let (x, y) = (r(e) * w, r(e + 1) * h); let ed = ((x / w - 0.5).abs().max((y / h - 0.5).abs())) * 2.0; if r(e + 2) > ed * ed + 0.08 { continue; } let z = 0.9 + r(e + 3) * 1.7; let k = [0u8, 1, 0, 1, 2][(r(e + 4) * 5.) as usize]; v.push(Prim { x, y, a: z * if k == 1 { 1.5 } else { 1.0 }, b: z * if k == 1 { 0.55 } else { 1.0 }, r: r(e + 5) * 6.3, k, c: pal[(r(e + 6) * 5.) as usize], o: 0.85 }) },
        11 => for i in 0..(area / 150.0) as u32 { let e = i * 7; let z = 0.8 + r(e + 2).powi(3) * 5.0; v.push(Prim { x: r(e) * w, y: r(e + 1) * h, a: z, b: z * (0.45 + r(e + 3) * 0.5), r: r(e + 4) * 6.3, k: if r(e + 5) > 0.5 { 1 } else { 2 }, c: pal[(r(e + 6) * 5.) as usize], o: 0.75 }) },
        14 => for i in 0..46 { let e = i * 6; let z = 5.0 + r(e + 2) * 22.0; let (x, y) = (r(e) * w, r(e + 1) * h); let c = pal[(r(e + 3) * 5.) as usize]; v.push(Prim { x, y, a: z, b: z, r: 0., k: 0, c, o: 0.05 + r(e + 4) * 0.14 }); v.push(Prim { x, y, a: z, b: 0.25, r: 0., k: 5, c, o: 0.22 }) },
        17 => for i in 0..(area / 170.0) as u32 { let e = i * 5; let z = 0.12 + r(e + 2).powi(6) * 0.9; let (x, y) = (r(e) * w, r(e + 1) * h); v.push(Prim { x, y, a: z, b: z, r: 0., k: 0, c: c3, o: 0.45 + r(e + 3) * 0.55 }); if z > 0.6 { v.push(Prim { x, y, a: z * 6., b: 0., r: 0., k: 3, c: c3, o: 0.35 }) } },
        20 => { let l = w.min(h); let g = mix(c2, c3, 0.3); for (i, (x, y, a)) in [(w + 2., h * 0.02, 2.5f32), (w * 0.72, -2., 2.2), (w + 2., h * 0.3, 2.3), (-2., h * 0.98, -0.6), (w * 0.28, h + 2., -0.95), (-2., h * 0.7, -0.75)].into_iter().enumerate() { let k = i as u32; sprig(&mut v, x, y, a, l * (0.2 + 0.1 * r(k)), if k % 2 == 0 { c2 } else { g }, c3, s + k * 17) } }
        21 => { let l = w.min(h); for (i, (x, y, a)) in [(w + 1., h * 0.14, 2.6f32), (w * 0.84, -1., 2.0), (-1., h * 0.86, -0.5), (w * 0.16, h + 1., -1.1)].into_iter().enumerate() { sprig(&mut v, x, y, a, l * 0.2, mix(c3, [255.; 3], 0.25), c3, s + i as u32 * 13) }
            for (i, (x, y, z)) in [(0.955f32, 0.045f32, 0.085f32), (0.87, 0.02, 0.05), (0.985, 0.135, 0.055), (0.045, 0.955, 0.085), (0.13, 0.985, 0.05), (0.015, 0.865, 0.055)].into_iter().enumerate() { bloom(&mut v, x * w, y * h, z * l, if i % 3 == 1 { mix(c2, [255., 240., 220.], 0.55) } else { c2 }, s + i as u32 * 31) } }
        23 => { let l = w.min(h); let c = [mix(c2, c1, 0.25), mix(c3, c1, 0.25), mix(c2, c1, 0.55), mix(c3, c1, 0.6)]; for (i, (x, y, z)) in [(0.98f32, 0.03f32, 0.3f32), (0.03, 0.97, 0.34), (0.02, 0.1, 0.13), (0.96, 0.9, 0.15)].into_iter().enumerate() { v.push(Prim { x: x * w, y: y * h, a: z * l, b: z * l * (0.7 + 0.3 * r(i as u32)), r: r(i as u32 + 9) * 3., k: 0, c: c[i], o: 1. }) }
            for i in 0..26 { let e = 100 + i * 4; v.push(Prim { x: w * 0.02 + (i % 7) as f32 * 4.2, y: h * 0.66 + (i / 7) as f32 * 4.2, a: 0.65, b: 0.65, r: 0., k: 0, c: c3, o: 0.55 + 0.2 * r(e) }) } v.push(Prim { x: w * 0.93, y: h * 0.27, a: l * 0.05, b: 0.7, r: 0., k: 5, c: c2, o: 0.9 }) }
        _ => {}
    }
    v
}
/// Renders `bg` for a `w`×`h` mm page (coordinates start at -`off` mm) into `pw`×`ph` BGRA pixels.
pub fn render(bg: &Bg, w: f32, h: f32, off: f32, pw: usize, ph: usize) -> Vec<u8> {
    let mut out = vec![255u8; pw * ph * 4]; let (c1, c2, c3) = (rgb(bg.c[0]), rgb(bg.c[1]), rgb(bg.c[2])); let s = bg.seed; let pr = prims(bg, w, h);
    let sx = (w + 2. * off) / pw as f32; let sy = (h + 2. * off) / ph as f32; let aa = sx.max(0.02); let l = w.min(h);
    let nt = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).min(8); let band = ph.div_ceil(nt);
    std::thread::scope(|sc| for (bi, chunk) in out.chunks_mut(band * pw * 4).enumerate() { let pr = &pr; sc.spawn(move || {
        for (ry, row) in chunk.chunks_mut(pw * 4).enumerate() {
            let y = ((bi * band + ry) as f32 + 0.5) * sy - off;
            let act: Vec<&Prim> = pr.iter().filter(|p| (p.y - y).abs() < p.a.max(p.b) * 1.45 + aa).collect();
            for (ix, px) in row.chunks_mut(4).enumerate() {
                let x = (ix as f32 + 0.5) * sx - off; let (u, v) = (x / w, y / h);
                let mut c = match bg.kind {
                    0 | 11 | 23 => c1,
                    1 => { let t = (u * 0.35 + v * 0.75).clamp(0., 1.); if s % 3 == 2 { mix(c1, c2, u * 0.5 + (1. - v) * 0.6) } else { mix(c1, c2, t) } }
                    2 => mix(c1, c2, ((u - 0.5).powi(2) + (v - 0.45).powi(2)).sqrt() * 1.35),
                    3 => { let n = fbm(x / 26., y / 26., s, 4); let f = noise(x * 1.1, y * 5., s + 9) * 0.5 + noise(x * 4., y * 1.3, s + 4) * 0.5; let e = ss(0.62, 1.05, ((u - 0.5).abs().max((v - 0.5).abs())) * 2.); mul(mix(mix(c1, c2, n * 0.7), c2, e * 0.55), 0.985 + f * 0.03) }
                    4 | 29 => { let k = if bg.kind == 4 { 0.55 } else { 1.3 }; let a = (x / k * 3.1416).sin(); let b = (y / k * 3.1416).sin(); let ck = ((x / k).floor() + (y / k).floor()) as i32 & 1; let n = noise(x * 2.5 / k, y * 0.25, s) * 0.5 + noise(x * 0.25, y * 2.5 / k, s + 1) * 0.5; mix(c1, c2, 0.25 + n * 0.55 + if ck == 0 { a * a * 0.22 } else { b * b * 0.22 }) }
                    5 => { let wx = fbm(x / 60., y / 60., s, 4) * 95.; let wy = fbm(x / 60. + 9., y / 60. + 4., s + 7, 4) * 95.; let a = (fbm((x + wx) / 85., (y + wy) / 85., s + 20, 5) - 0.5).abs(); let b = (fbm((x - wy) / 120. + 3., (y + wx) / 120., s + 40, 5) - 0.5).abs(); let cl = fbm((x + wx) / 70., (y + wy) / 50., s + 3, 4); let mut c = mix(c1, c2, (cl - 0.42).max(0.) * 0.75); c = mix(c, c2, (1. - ss(0., 0.035, a)) * 0.6); mix(c, c3, (1. - ss(0., 0.008 + 0.006 * cl, b)) * 0.85) }
                    6 => { let q = fbm(x / 55. + fbm(x / 30., y / 30., s, 3) * 2., y / 55., s + 2, 5); let p = fbm(x / 70., y / 70. + q, s + 11, 5); let g = noise(x * 2.4, y * 2.4, s + 5); let e = |t: f32, a: f32| { let d = ss(a, a + 0.16, t); d * 0.75 + (1. - ((t - a - 0.05) / 0.035).abs()).max(0.) * 0.18 }; mul(mix(mix(c1, c2, e(q, 0.47) * 0.85), c3, e(p, 0.52) * 0.75), 0.985 + g * 0.022) }
                    7 | 14 | 17 => if bg.kind == 7 { c1 } else { let n = fbm(x / 80., y / 80., s, 4); mix(c1, c2, if bg.kind == 14 { (n - 0.35) * 0.55 } else { v * 0.55 + (n - 0.5) * 0.9 }) },
                    8 => { let p = 9.0; let r = (y / p).floor(); let o = if r as i32 & 1 == 0 { 0. } else { p / 2. }; let (a, b) = (((x + o) / p).fract_(), (y / p).fract_()); let d = ((a - 0.5).powi(2) + (b - 0.5).powi(2)).sqrt() * p; let k = h2(((x + o) / p).floor() as i32, r as i32, s); mix(c1, if k > 0.86 { c3 } else { c2 }, 0.5 + (1.35 - d) / aa) }
                    9 => { let p = 14.0; let t = (x / p).fract_() * p; let c = mix(c1, c2, (0.5 + (t - 7.) / aa).clamp(0., 1.) * (0.5 + (p - t) / aa).clamp(0., 1.)); mix(c, c3, line(t - 3.5, 0.35, aa) * 0.6) }
                    10 => { let p = 12.0; let f = |t: f32| { let q = (t / p).fract_() * p; (0.5 + (q - 6.) / aa).clamp(0., 1.) * (0.5 + (p - q) / aa).clamp(0., 1.) }; mix(mix(c1, c2, f(x) * 0.75), mix(c2, c3, 0.35), f(y) * 0.5) }
                    12 => { let mut c = c1; for i in 0..5 { let k = i as f32; let yy = h * (0.36 + k * 0.15) + (x / l * (5. + k) + k * 2.1 + s as f32).sin() * h * 0.035 + (x / l * 11. + k).sin() * h * 0.008; c = mix(c, mix(c2, c3, k / 5.), (0.5 + (y - yy) / aa).clamp(0., 1.) * 0.55) } c }
                    13 => { let p = l / 9.; let a = x / p + y / p * 0.577; let b = y / p * 1.1547; let (i, j) = (a.floor(), b.floor()); let up = (a - i) + (b - j) > 1.; mix(mix(c1, c2, h2(i as i32 * 2 + up as i32, j as i32, s)), c3, (h2(i as i32 * 2 + up as i32, j as i32, s + 5) - 0.72).max(0.) * 1.1) }
                    15 => { let n = fbm(x / 14., y / 14., s, 4); let f = noise(x * 0.9, y * 9., s + 1); let g = noise(x * 6., y * 6., s + 2); let sp = if noise(x * 1.8, y * 7., s + 6) > 0.93 { 0.25 } else { 0. }; mix(mul(mix(c1, c2, n * 0.8), 0.95 + f * 0.06 + g * 0.04), c3, sp * 0.5) }
                    16 => { let n = fbm(x / 40. + y / 90., y / 25., s, 5); let g = noise(x * 5., y * 5., s); let sw = noise((x + y * 0.6) / 3., (y - x * 0.6) / 50., s + 8); mix(mix(c1, c2, n * 0.9 + g * 0.1), c3, (sw - 0.62).max(0.) * 0.16 + (n - 0.55).max(0.) * 0.25) }
                    18 => { let p = l / 8.; let mut c = c1; for r in (-1..=2).rev() { let ry = (y / (p / 2.)).floor() + r as f32; let o = if ry as i32 & 1 == 0 { 0. } else { p / 2. }; let cx = ((x + o) / p).round() * p - o; let d = ((x - cx).powi(2) + (y - ry * p / 2. - p / 2.).powi(2)).sqrt(); if d < p / 2. && y < ry * p / 2. + p / 2. { c = c1; for k in 1..=4 { let q = p / 2. * k as f32 / 4.; c = mix(c, if k == 4 { c3 } else { mix(c2, c3, 0.45) }, line(d - q + 0.25, if k == 4 { 0.55 } else { 0.3 }, aa) * 0.8) } } } c }
                    19 => { let a = (y - h * 0.5).atan2(x - w * 0.5) / 6.2832 * 28.; let t = (a + 40.).fract_(); let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt(); let e = (aa * 28. / 6.2832 / (d * l).max(0.5)).min(0.5); let k = (0.5 + (0.25 - (t - 0.5).abs()) / e).clamp(0., 1.); mix(mix(c1, c2, k * ss(0.0, 0.25, d)), c3, ss(0.45, 1.0, d) * 0.25) }
                    20 | 21 => { let n = fbm(x / 60., y / 60., s, 4); mul(mix(c1, mix(c1, c2, 0.18), n), 0.99 + noise(x * 3., y * 3., s) * 0.016) }
                    22 => { let p = 12.; let t = (y + ((x / p).fract_() - 0.5).abs() * p) / 9.; let q = t.fract_() * 9.; mix(c1, c2, (0.5 + (q - 4.5) / aa).clamp(0., 1.) * (0.5 + (9. - q) / aa).clamp(0., 1.)) }
                    24 => { let d = x.min(y).min(w - x).min(h - y); let m = l * 0.03; let n = noise(x * 3., y * 3., s); let mut c = mul(c1, 0.992 + n * 0.012); c = mix(c, c2, line(d - m, 0.7, aa)); mix(c, c3, line(d - m - 1.8, 0.28, aa)) }
                    26 => { let p = l / 10.; let q = |x: f32, y: f32| { let (a, b) = ((x / p).fract_() - 0.5, (y / p).fract_() - 0.5); let r = (a * a + b * b).sqrt(); let t = b.atan2(a); line((r - 0.30 - 0.11 * (t * 4.).cos()) * p, 0.42, aa).max(line((r - 0.12 - 0.04 * (t * 8.).cos()) * p, 0.3, aa)) }; let k = q(x, y).max(q(x + p / 2., y + p / 2.)); let e = ss(0.25, 0.75, ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt()); mix(c1, mix(c2, c3, 0.22), k * (0.35 + 0.65 * e)) }
                    27 => { let p = l / 7.; let bi = (x / p).floor(); let o = h2(bi as i32, 3, s) * 90.; let n = fbm(x / 2.6 + bi * 7., (y + o) / 85., s, 4); let g = noise(x * 3., (y + o) / 9., s + 2); let ring = ((n * 9. + fbm(x / 9., (y + o) / 60., s + 5, 2) * 5.) * 3.1416).sin() * 0.5 + 0.5; let mut c = mix(c1, c2, ring * 0.45 + g * 0.25 + h2(bi as i32, 9, s) * 0.3); let e = (x / p).fract_() * p; c = mix(c, c3, (1. - ss(0., 0.7, e.min(p - e))) * 0.7); c }
                    28 => { let p = l / 9.; let (a, b) = (x / p, y / p / 0.866); let r = b.floor(); let mut best = (9f32, 9f32, 0, 0); for j in 0..2 { for i in -1..2 { let ry = r + j as f32; let cx = (a - if ry as i32 & 1 == 0 { 0. } else { 0.5 }).round() + i as f32; let ax = cx + if ry as i32 & 1 == 0 { 0. } else { 0.5 }; let d = ((a - ax).powi(2) + ((b - ry) * 0.866).powi(2)).sqrt(); if d < best.0 { best = (d, best.0, cx as i32, ry as i32) } else if d < best.1 { best.1 = d } } } let e = (best.1 - best.0) * p; mix(mix(c1, c2, h2(best.2, best.3, s).powi(2)), c3, (1. - ss(0., 1.1, e)) * 0.35) }
                    _ => c1,
                };
                for p in &act { let k = p.cov(x, y, aa) * p.o; if k > 0.0 { c = mix(c, p.c, k) } }
                // half a level of dither avoids banding in print
                let d = h2(ix as i32, (bi * band + ry) as i32, 77) - 0.5;
                for i in 0..3 { px[i] = (c[2 - i] + d + 0.5).clamp(0., 255.) as u8 }
            }
        }
    }); });
    out
}
trait Fr { fn fract_(self) -> f32; }
impl Fr for f32 { fn fract_(self) -> f32 { self - self.floor() } }
