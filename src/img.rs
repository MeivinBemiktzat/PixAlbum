//! Plain RGB/BGRA pixel helpers, EXIF parsing and photo quality measurements.
#[derive(Clone, Default)]
pub struct Rgb { pub w: usize, pub h: usize, pub d: Vec<u8> }
impl Rgb {
    pub fn px(&self, x: usize, y: usize) -> [f32; 3] { let i = (y * self.w + x) * 3; [self.d[i] as f32, self.d[i + 1] as f32, self.d[i + 2] as f32] }
    pub fn sample(&self, x: f32, y: f32) -> [f32; 3] {
        let x = x.clamp(0.0, self.w as f32 - 1.001); let y = y.clamp(0.0, self.h as f32 - 1.001);
        let (x0, y0) = (x as usize, y as usize); let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (a, b, c, d) = (self.px(x0, y0), self.px(x1, y0), self.px(x0, y1), self.px(x1, y1));
        let mut o = [0.0; 3];
        for i in 0..3 { o[i] = (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy }
        o
    }
    /// Area-averaged resize.
    pub fn resize(&self, w: usize, h: usize) -> Rgb {
        let mut d = Vec::with_capacity(w * h * 3);
        let (sx, sy) = (self.w as f32 / w as f32, self.h as f32 / h as f32);
        for y in 0..h {
            let (y0, y1) = ((y as f32 * sy) as usize, (((y + 1) as f32 * sy).ceil() as usize).clamp(1, self.h));
            for x in 0..w {
                let (x0, x1) = ((x as f32 * sx) as usize, (((x + 1) as f32 * sx).ceil() as usize).clamp(1, self.w));
                if sx <= 1.0 && sy <= 1.0 { let p = self.sample((x as f32 + 0.5) * sx - 0.5, (y as f32 + 0.5) * sy - 0.5); for c in p { d.push(c as u8) } continue; }
                let mut s = [0u32; 3]; let mut n = 0;
                for yy in y0..y1 { let r = &self.d[(yy * self.w + x0) * 3..(yy * self.w + x1) * 3]; for p in r.chunks_exact(3) { s[0] += p[0] as u32; s[1] += p[1] as u32; s[2] += p[2] as u32; n += 1 } }
                for c in s { d.push((c / n.max(1)) as u8) }
            }
        }
        Rgb { w, h, d }
    }
    pub fn gray(&self) -> Vec<f32> { self.d.chunks_exact(3).map(|p| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32).collect() }
}

#[derive(Clone, Default, Debug)]
pub struct Quality { pub sharp: f32, pub expo: f32, pub contrast: f32, pub color: f32, pub hash: [u64; 2], pub tone: Vec<u8> }

fn tile_sharp(g: &[f32], w: usize, x0: usize, y0: usize, x1: usize, y1: usize) -> f32 {
    let (mut s, mut s2, mut n) = (0f32, 0f32, 0f32);
    for y in y0.max(1)..y1 { for x in x0.max(1)..x1 {
        let i = y * w + x; if i + w >= g.len() || x + 1 >= w { continue; }
        let l = 4.0 * g[i] - g[i - 1] - g[i + 1] - g[i - w] - g[i + w];
        s += l; s2 += l * l; n += 1.0;
    } }
    if n < 1.0 { 0.0 } else { s2 / n - (s / n) * (s / n) }
}
/// Maps laplacian variance to 0..1 (0.35 is roughly the limit of a visibly blurred picture).
fn sharp_curve(v: f32) -> f32 { ((v.max(0.5).ln() - 1.6) / 5.4).clamp(0.0, 1.0) }

pub fn quality(im: &Rgb) -> Quality {
    let g = im.gray(); let (w, h) = (im.w, im.h);
    let mut t = vec![];
    for ty in 0..8 { for tx in 0..8 { t.push(tile_sharp(&g, w, tx * w / 8, ty * h / 8, (tx + 1) * w / 8, (ty + 1) * h / 8)) } }
    t.sort_by(|a, b| b.total_cmp(a));
    let sharp = sharp_curve(t[3..9].iter().sum::<f32>() / 6.0);
    let n = g.len() as f32; let mean = g.iter().sum::<f32>() / n;
    let sd = (g.iter().map(|x| (x - mean) * (x - mean)).sum::<f32>() / n).sqrt();
    let lo = g.iter().filter(|x| **x < 12.0).count() as f32 / n; let hi = g.iter().filter(|x| **x > 249.0).count() as f32 / n;
    let expo = (1.0 - ((mean - 122.0).abs() / 105.0).powi(2) - (lo - 0.12).max(0.0) * 1.1 - (hi - 0.08).max(0.0) * 1.4).clamp(0.0, 1.0);
    let (mut rg, mut yb) = (0.0, 0.0);
    for p in im.d.chunks_exact(3) { let (r, g, b) = (p[0] as f32, p[1] as f32, p[2] as f32); rg += (r - g).abs(); yb += ((r + g) / 2.0 - b).abs() }
    let color = ((rg + yb) / n / 70.0).clamp(0.0, 1.0);
    let s = im.resize(9, 9).gray(); let mut hash = [0u64; 2];
    for y in 0..8 { for x in 0..8 { let b = y * 8 + x; if s[y * 9 + x] > s[y * 9 + x + 1] { hash[0] |= 1 << b } if s[y * 9 + x] > s[(y + 1) * 9 + x] { hash[1] |= 1 << b } } }
    Quality { sharp, expo, contrast: (sd / 62.0).min(1.0), color, hash, tone: im.resize(4, 4).d }
}
/// Sharpness inside a normalized rectangle.
pub fn region_sharp(im: &Rgb, r: [f32; 4]) -> f32 {
    let x0 = (r[0].max(0.0) * im.w as f32) as usize; let y0 = (r[1].max(0.0) * im.h as f32) as usize;
    let cw = ((r[2] * im.w as f32) as usize).min(im.w - x0.min(im.w)); let ch = ((r[3] * im.h as f32) as usize).min(im.h - y0.min(im.h));
    if cw < 12 || ch < 12 { return 0.5; }
    let mut d = Vec::with_capacity(cw * ch * 3);
    for y in y0..y0 + ch { d.extend_from_slice(&im.d[(y * im.w + x0) * 3..(y * im.w + x0 + cw) * 3]) }
    let c = Rgb { w: cw, h: ch, d };
    // normalise the face to a common size so that the measure does not depend on face size
    let s = 96.0 / cw.max(ch) as f32; let c = if s < 1.0 { c.resize((cw as f32 * s) as usize, (ch as f32 * s) as usize) } else { c };
    let g = c.gray(); sharp_curve(tile_sharp(&g, c.w, 0, 0, c.w, c.h) * if s > 1.0 { 0.55 } else { 0.8 })
}
pub fn similar(a: &Quality, b: &Quality, dt: i64) -> bool {
    let h = (a.hash[0] ^ b.hash[0]).count_ones() + (a.hash[1] ^ b.hash[1]).count_ones();
    let lim = if dt.abs() <= 12 { 34 } else if dt.abs() <= 120 { 24 } else { 14 };
    if h > lim || a.tone.len() != b.tone.len() { return false; }
    let td: i32 = a.tone.iter().zip(&b.tone).map(|(x, y)| (*x as i32 - *y as i32).abs()).sum();
    td / (a.tone.len().max(1) as i32) < 26
}

/// (orientation 1..8, unix-like local time or 0)
pub fn exif(b: &[u8]) -> (u8, i64) {
    let r = exif_inner(b); r.unwrap_or((1, 0))
}
fn exif_inner(b: &[u8]) -> Option<(u8, i64)> {
    let t = if b.starts_with(&[0xff, 0xd8]) {
        let mut i = 2; loop {
            if *b.get(i)? != 0xff { return None; }
            let m = *b.get(i + 1)?; let l = u16::from_be_bytes([*b.get(i + 2)?, *b.get(i + 3)?]) as usize;
            if m == 0xe1 && b.get(i + 4..i + 10) == Some(b"Exif\0\0") { break b.get(i + 10..(i + 2 + l).min(b.len()))?; }
            if m == 0xda { return None; } i += 2 + l;
        }
    } else { let i = b.windows(6).take(400_000).position(|w| w == b"Exif\0\0")?; &b[i + 6..] };
    let le = match t.get(..2)? { b"II" => true, b"MM" => false, _ => return None };
    let u16_ = |i: usize| -> Option<usize> { let s = [*t.get(i)?, *t.get(i + 1)?]; Some(if le { u16::from_le_bytes(s) } else { u16::from_be_bytes(s) } as usize) };
    let u32_ = |i: usize| -> Option<usize> { let s: [u8; 4] = t.get(i..i + 4)?.try_into().ok()?; Some(if le { u32::from_le_bytes(s) } else { u32::from_be_bytes(s) } as usize) };
    let mut o = 1; let mut time = 0; let mut ifds = vec![u32_(4)?]; let mut k = 0;
    while k < ifds.len() && k < 4 {
        let p = ifds[k]; k += 1; let Some(n) = u16_(p) else { break };
        for e in 0..n.min(300) {
            let q = p + 2 + e * 12; let Some(tag) = u16_(q) else { break };
            match tag {
                0x112 => o = u16_(q + 8).unwrap_or(1) as u8,
                0x8769 => if let Some(x) = u32_(q + 8) { ifds.push(x) },
                0x132 | 0x9003 => if let Some(s) = u32_(q + 8).and_then(|x| t.get(x..x + 19)) { if let Some(v) = parse_dt(s) { if tag == 0x9003 || time == 0 { time = v } } },
                _ => {}
            }
        }
    }
    Some((if (1..=8).contains(&o) { o } else { 1 }, time))
}
fn parse_dt(s: &[u8]) -> Option<i64> {
    let n = |a: usize, b: usize| std::str::from_utf8(&s[a..b]).ok()?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    if y < 1900 || !(1..=12).contains(&m) || !(1..=31).contains(&d) { return None; }
    Some(days(y, m, d) * 86400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?)
}
pub fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y }; let era = y.div_euclid(400); let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1; era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}
pub fn civil(t: i64) -> (i64, i64, i64) {
    let z = t.div_euclid(86400) + 719468; let era = z.div_euclid(146097); let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; (yoe + era * 400 + (m <= 2) as i64, m, doy - (153 * mp + 2) / 5 + 1)
}
pub const MONTHS: [&str; 12] = ["ינואר", "פברואר", "מרץ", "אפריל", "מאי", "יוני", "יולי", "אוגוסט", "ספטמבר", "אוקטובר", "נובמבר", "דצמבר"];
pub fn date_str(t: i64) -> String { if t == 0 { return "ללא תאריך".into(); } let (y, m, d) = civil(t); format!("{} ב{} {}", d, MONTHS[(m - 1) as usize], y) }
pub fn month_str(t: i64) -> String { if t == 0 { return "ללא תאריך".into(); } let (y, m, _) = civil(t); format!("{} {}", MONTHS[(m - 1) as usize], y) }
pub fn iso(t: i64) -> String { if t == 0 { return String::new(); } let (y, m, d) = civil(t); format!("{y:04}-{m:02}-{d:02}") }
