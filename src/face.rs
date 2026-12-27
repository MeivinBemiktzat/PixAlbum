//! Face detection, alignment, identity embedding, eye state, expression and gaze direction.
use crate::img::{region_sharp, Rgb};
use pxnn::{dot, Net, T};
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct Face {
    pub r: [f32; 4], pub lm: [[f32; 2]; 5], pub score: f32, pub emb: Vec<i8>,
    /// probability that both eyes are open; negative = too small to judge
    pub eyes: f32, pub smile: f32, pub expr: u8, pub look: f32, pub sharp: f32, pub person: u32,
}
pub const EXPR: [&str; 7] = ["כועס", "מסתייג", "חושש", "שמח", "רגוע", "עצוב", "מופתע"];
pub struct Models { det: Net, rec: Net, fer: Net, eye: Net }

impl Models {
    pub fn load(dir: &Path) -> std::io::Result<Models> {
        Ok(Models { det: Net::load(&dir.join("yunet.pxm"))?, rec: Net::load(&dir.join("sface.pxm"))?, fer: Net::load(&dir.join("fer.pxm"))?, eye: Net::load(&dir.join("eye.pxm"))? })
    }
    pub fn analyze(&self, im: &Rgb) -> Vec<Face> {
        let mut fs = self.detect(im, 800);
        fs.truncate(40);
        for f in &mut fs {
            let (w, h) = (im.w as f32, im.h as f32);
            let c = align(im, &f.lm);
            let v = self.rec.run(tensor(&c, |x| x, false)).remove(0).d;
            let n = dot(&v, &v).sqrt().max(1e-6);
            f.emb = v.iter().map(|x| (x / n * 255.0).round().clamp(-127.0, 127.0) as i8).collect();
            let e = softmax(&self.fer.run(tensor(&c, |x| x / 127.5 - 1.0, false))[0].d);
            f.smile = e[3];
            f.expr = (0..7).max_by(|a, b| e[*a].total_cmp(&e[*b])).unwrap() as u8;
            let p: Vec<[f32; 2]> = f.lm.iter().map(|p| [p[0] * w, p[1] * h]).collect();
            let (ex, ey) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
            let d = (ex * ex + ey * ey).sqrt();
            // for profiles the eye distance shrinks, so use the face width as a floor
            let side = (d * 0.86).max(f.r[2] * w * 0.32);
            f.eyes = if f.r[2] * w < 34.0 { -1.0 } else {
                let mut o = [0.0; 2];
                // three crop sizes are averaged; a photo counts as "eyes closed" only when both eyes agree
                for i in 0..2 { for k in [0.76f32, 1.0, 1.3] { let q = self.eye.run(tensor(&crop_rot(im, p[i], side * k, ey.atan2(ex), 32), |x| (x - 127.0) / 255.0, true)).remove(0).d; o[i] += softmax(&q)[1] / 3.0 } }
                o[0].max(o[1]) * 0.75 + o[0].min(o[1]) * 0.25
            };
            f.look = frontal(&p);
            f.sharp = region_sharp(im, f.r);
        }
        fs
    }
    pub fn detect(&self, im: &Rgb, side: usize) -> Vec<Face> {
        let s = (side as f32 / im.w.max(im.h) as f32).min(2.0);
        let (w, h) = (((im.w as f32 * s) as usize).max(8), ((im.h as f32 * s) as usize).max(8));
        let r = im.resize(w, h); let (pw, ph) = (w.div_ceil(32) * 32, h.div_ceil(32) * 32);
        let mut t = T { c: 3, h: ph, w: pw, d: vec![0.0; 3 * pw * ph] };
        for y in 0..h { for x in 0..w { for c in 0..3 { t.d[(c * ph + y) * pw + x] = r.d[(y * w + x) * 3 + 2 - c] as f32 } } }
        let o = self.det.run(t); let mut v = vec![];
        for (k, st) in [8f32, 16.0, 32.0].into_iter().enumerate() {
            let (cls, obj, bb, kp) = (&o[k], &o[k + 3], &o[k + 6], &o[k + 9]); let n = cls.h * cls.w;
            for i in 0..n {
                let sc = (cls.d[i].clamp(0.0, 1.0) * obj.d[i].clamp(0.0, 1.0)).sqrt(); if sc < 0.72 { continue; }
                let (cx, cy) = ((i % cls.w) as f32, (i / cls.w) as f32);
                let (x, y) = ((cx + bb.d[i]) * st, (cy + bb.d[n + i]) * st); let (bw, bh) = (bb.d[2 * n + i].exp() * st, bb.d[3 * n + i].exp() * st);
                let mut lm = [[0.0; 2]; 5];
                for j in 0..5 { lm[j] = [(kp.d[2 * j * n + i] + cx) * st / w as f32, (kp.d[(2 * j + 1) * n + i] + cy) * st / h as f32] }
                v.push(Face { r: [(x - bw / 2.0) / w as f32, (y - bh / 2.0) / h as f32, bw / w as f32, bh / h as f32], lm, score: sc, ..Default::default() });
            }
        }
        v.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut out: Vec<Face> = vec![];
        for f in v { if out.iter().all(|g| iou(&f.r, &g.r) < 0.3) { out.push(f) } }
        out.sort_by(|a, b| (b.r[2] * b.r[3]).total_cmp(&(a.r[2] * a.r[3])));
        out
    }
}
pub fn sim(a: &[i8], b: &[i8]) -> f32 {
    if a.len() != b.len() || a.is_empty() { return 0.0; }
    let (mut s, mut x, mut y) = (0i32, 0i32, 0i32);
    for (p, q) in a.iter().zip(b) { let (p, q) = (*p as i32, *q as i32); s += p * q; x += p * p; y += q * q }
    s as f32 / ((x as f32) * (y as f32)).sqrt().max(1.0)
}
fn iou(a: &[f32; 4], b: &[f32; 4]) -> f32 {
    let w = (a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]); let h = (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]);
    if w <= 0.0 || h <= 0.0 { return 0.0; } let i = w * h; i / (a[2] * a[3] + b[2] * b[3] - i)
}
fn softmax(v: &[f32]) -> Vec<f32> { let m = v.iter().cloned().fold(f32::MIN, f32::max); let e: Vec<f32> = v.iter().map(|x| (x - m).exp()).collect(); let s: f32 = e.iter().sum(); e.iter().map(|x| x / s).collect() }
/// 1 = looking straight at the lens, 0 = profile. Uses nose position relative to the eyes and mouth.
fn frontal(p: &[[f32; 2]]) -> f32 {
    let (ex, ey) = (p[1][0] - p[0][0], p[1][1] - p[0][1]); let d = (ex * ex + ey * ey).sqrt().max(1.0); let (ux, uy) = (ex / d, ey / d);
    let c = [(p[0][0] + p[1][0]) / 2.0, (p[0][1] + p[1][1]) / 2.0]; let m = [(p[3][0] + p[4][0]) / 2.0, (p[3][1] + p[4][1]) / 2.0];
    let pr = |q: [f32; 2]| ((q[0] - c[0]) * ux + (q[1] - c[1]) * uy, -(q[0] - c[0]) * uy + (q[1] - c[1]) * ux);
    let (nx, ny) = pr(p[2]); let (mx, my) = pr(m); let my = my.max(d * 0.3);
    let yaw = ((nx - mx * (ny / my)) / d).abs().max((nx / d).abs() * 0.8);
    let pitch = ny / my; // about 0.55 when level
    let wide = (d / my / 0.95).min(1.0); // narrow eye distance means the head is turned
    ((1.0 - ((yaw - 0.05).max(0.0) / 0.26).powi(2)) * (1.0 - ((pitch - 0.56).abs() - 0.12).max(0.0) * 2.6) * (0.4 + 0.6 * wide)).clamp(0.0, 1.0)
}
fn tensor(im: &Rgb, f: impl Fn(f32) -> f32, bgr: bool) -> T {
    let n = im.w * im.h; let mut t = T { c: 3, h: im.h, w: im.w, d: vec![0.0; n * 3] };
    for i in 0..n { for c in 0..3 { t.d[c * n + i] = f(im.d[i * 3 + if bgr { 2 - c } else { c }] as f32) } } t
}
fn crop_rot(im: &Rgb, c: [f32; 2], side: f32, ang: f32, n: usize) -> Rgb {
    let (s, k) = ang.sin_cos(); let q = side / n as f32; let mut d = Vec::with_capacity(n * n * 3);
    for y in 0..n { for x in 0..n { let (a, b) = ((x as f32 + 0.5 - n as f32 / 2.0) * q, (y as f32 + 0.5 - n as f32 / 2.0) * q); for v in im.sample(c[0] + a * k - b * s, c[1] + a * s + b * k) { d.push(v as u8) } } }
    Rgb { w: n, h: n, d }
}
/// Similarity-aligned 112x112 crop.
fn align(im: &Rgb, lm: &[[f32; 2]; 5]) -> Rgb {
    const T5: [[f32; 2]; 5] = [[38.2946, 51.6963], [73.5318, 51.5014], [56.0252, 71.7366], [41.5493, 92.3655], [70.7299, 92.2041]];
    let p: Vec<[f32; 2]> = lm.iter().map(|q| [q[0] * im.w as f32, q[1] * im.h as f32]).collect();
    // least squares for template -> image: x' = a x - b y + tx ; y' = b x + a y + ty
    let (mut mx, mut my, mut mu, mut mv) = (0.0, 0.0, 0.0, 0.0);
    for i in 0..5 { mx += T5[i][0] / 5.0; my += T5[i][1] / 5.0; mu += p[i][0] / 5.0; mv += p[i][1] / 5.0 }
    let (mut a, mut b, mut n) = (0.0, 0.0, 0.0);
    for i in 0..5 { let (x, y, u, v) = (T5[i][0] - mx, T5[i][1] - my, p[i][0] - mu, p[i][1] - mv); a += x * u + y * v; b += x * v - y * u; n += x * x + y * y }
    a /= n; b /= n;
    let mut d = Vec::with_capacity(112 * 112 * 3);
    // average a few samples when the source face is larger than the crop
    let sc = (a * a + b * b).sqrt(); let k = (sc.ceil() as usize).clamp(1, 4);
    for y in 0..112 { for x in 0..112 {
        let mut s = [0f32; 3];
        for j in 0..k { for i in 0..k { let (fx, fy) = (x as f32 + (i as f32 + 0.5) / k as f32 - 0.5 - mx, y as f32 + (j as f32 + 0.5) / k as f32 - 0.5 - my); let q = im.sample(a * fx - b * fy + mu, b * fx + a * fy + mv); for c in 0..3 { s[c] += q[c] } } }
        for c in s { d.push((c / (k * k) as f32) as u8) }
    } }
    Rgb { w: 112, h: 112, d }
}

/// Groups faces into people. `seeds` are the embeddings of already known people (kept stable).
/// Returns for each face an index: < seeds.len() for a known person, otherwise a new cluster.
pub fn cluster(emb: &[&[i8]], weight: &[f32], seeds: &[Vec<Vec<i8>>]) -> (Vec<usize>, usize) {
    type C = (Vec<f32>, f32);
    fn add(c: &mut C, e: &[i8], w: f32) { for (a, b) in c.0.iter_mut().zip(e) { *a += *b as f32 / 127.0 * w } c.1 += w }
    fn cs(c: &C, e: &[i8]) -> f32 { let (mut s, mut x, mut y) = (0.0, 0.0, 0.0); for (a, b) in c.0.iter().zip(e) { let b = *b as f32; s += a * b; x += a * a; y += b * b } s / (x * y).sqrt().max(1e-6) }
    let dim = 128; let mut cl: Vec<C> = vec![];
    for s in seeds { let mut c = (vec![0.0; dim], 0.0); for e in s { add(&mut c, e, 1.0) } cl.push(c) }
    let mut ord: Vec<usize> = (0..emb.len()).collect(); ord.sort_by(|a, b| weight[*b].total_cmp(&weight[*a]));
    let mut asg = vec![usize::MAX; emb.len()];
    for &i in &ord {
        let b = cl.iter().enumerate().map(|(k, c)| (k, cs(c, emb[i]))).max_by(|a, b| a.1.total_cmp(&b.1));
        let k = match b { Some((k, s)) if s > 0.44 => k, _ => { cl.push((vec![0.0; dim], 0.0)); cl.len() - 1 } };
        asg[i] = k; add(&mut cl[k], emb[i], weight[i].max(0.1));
    }
    let cc = |a: &C, b: &C| { let (mut s, mut x, mut y) = (0.0, 0.0, 0.0); for (p, q) in a.0.iter().zip(&b.0) { s += p * q; x += p * p; y += q * q } s / (x * y).sqrt().max(1e-6) };
    for _ in 0..3 {
        // merge clusters whose centres agree (never merges two known people)
        loop {
            let mut best = (0.56, 0, 0);
            for i in 0..cl.len() { if cl[i].1 == 0.0 { continue; } for j in (i + 1).max(seeds.len())..cl.len() { if cl[j].1 > 0.0 { let s = cc(&cl[i], &cl[j]); if s > best.0 { best = (s, i, j) } } } }
            if best.1 == best.2 { break; }
            let (v, w) = std::mem::take(&mut cl[best.2]); for (a, b) in cl[best.1].0.iter_mut().zip(&v) { *a += b } cl[best.1].1 += w; cl[best.2] = (vec![0.0; dim], 0.0);
            for a in &mut asg { if *a == best.2 { *a = best.1 } }
        }
        // reassign to the closest centre
        for i in 0..emb.len() { if let Some((k, s)) = cl.iter().enumerate().filter(|c| c.1 .1 > 0.0).map(|(k, c)| (k, cs(c, emb[i]))).max_by(|a, b| a.1.total_cmp(&b.1)) { if s > 0.40 { asg[i] = k } } }
        for (k, c) in cl.iter_mut().enumerate() { *c = (vec![0.0; dim], 0.0); if let Some(s) = seeds.get(k) { for e in s { add(c, e, 1.0) } } }
        for i in 0..emb.len() { add(&mut cl[asg[i]], emb[i], weight[i].max(0.1)) }
    }
    let mut map = vec![usize::MAX; cl.len()]; for (k, m) in map.iter_mut().enumerate().take(seeds.len()) { *m = k }
    let mut n = seeds.len();
    for a in &mut asg { if map[*a] == usize::MAX { map[*a] = n; n += 1 } *a = map[*a] }
    (asg, n)
}
