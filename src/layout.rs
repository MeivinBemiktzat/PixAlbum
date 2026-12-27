//! Page composition: slicing-tree layouts that adapt to photo proportions plus free-form designs.
use std::sync::OnceLock;
#[derive(Clone, Debug)]
pub enum Node { Leaf, Row(Vec<Node>), Col(Vec<Node>) }
#[derive(Clone, Copy, Debug, Default)]
pub struct Slot { pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub rot: f32, /// 255 = style default
    pub shape: u8, pub frame: u8 }
#[derive(Clone, Debug)]
pub enum Body { Tree(Node), Free(Vec<Slot>) }
#[derive(Clone, Debug)]
pub struct Layout { pub n: usize, pub body: Body, pub bleed: bool }
pub const MAXN: usize = 12;

fn comps(n: usize, maxk: usize) -> Vec<Vec<usize>> {
    fn go(n: usize, k: usize, cur: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) { if n == 0 { if cur.len() > 1 { out.push(cur.clone()) } return; } if k == 0 { return; } for i in 1..=n { cur.push(i); go(n - i, k - 1, cur, out); cur.pop(); } }
    let mut o = vec![]; go(n, maxk, &mut vec![], &mut o); o
}
fn trees(n: usize, row: bool, depth: usize) -> Vec<Node> {
    if n == 1 { return vec![Node::Leaf]; } if depth == 0 { return vec![]; }
    let mut out = vec![];
    for c in comps(n, 4) {
        let mut acc: Vec<Vec<Node>> = vec![vec![]];
        for p in c { let sub = trees(p, !row, depth - 1); let mut nx = vec![]; for a in &acc { for s in sub.iter().take(8) { let mut b = a.clone(); b.push(s.clone()); nx.push(b) } } acc = nx; if acc.len() > 400 { acc.truncate(400) } }
        for a in acc { out.push(if row { Node::Row(a) } else { Node::Col(a) }) }
        if out.len() > 3000 { break; }
    }
    out
}
fn aspect(n: &Node, a: &[f32], i: &mut usize) -> f32 {
    match n { Node::Leaf => { *i += 1; a[*i - 1] } Node::Row(c) => c.iter().map(|x| aspect(x, a, i)).sum(), Node::Col(c) => 1.0 / c.iter().map(|x| 1.0 / aspect(x, a, i)).sum::<f32>() }
}
fn place(n: &Node, a: &[f32], i: &mut usize, r: [f32; 4], gap: f32, out: &mut Vec<Slot>) {
    match n {
        Node::Leaf => { *i += 1; out.push(Slot { x: r[0], y: r[1], w: r[2], h: r[3], rot: 0.0, shape: 255, frame: 255 }) }
        Node::Row(c) | Node::Col(c) => {
            let row = matches!(n, Node::Row(_)); let mut j = *i;
            let mut w: Vec<f32> = c.iter().map(|x| { let v = aspect(x, a, &mut j); if row { v } else { 1.0 / v } }).collect();
            let s: f32 = w.iter().sum(); let k = w.len() as f32; for v in &mut w { *v = (*v / s).max(0.45 / k) } let s: f32 = w.iter().sum();
            let tot = (if row { r[2] } else { r[3] }) - gap * (k - 1.0); let mut p = 0.0;
            for (x, v) in c.iter().zip(&w) { let l = tot * v / s; place(x, a, i, if row { [r[0] + p, r[1], l, r[3]] } else { [r[0], r[1] + p, r[2], l] }, gap, out); p += l + gap }
        }
    }
}
fn s(x: f32, y: f32, w: f32, h: f32, rot: f32, shape: u8, frame: u8) -> Slot { Slot { x, y, w, h, rot, shape, frame } }
fn free(n: usize) -> Vec<(Vec<Slot>, bool)> {
    let mut o: Vec<(Vec<Slot>, bool)> = vec![];
    let nf = n as f32;
    match n {
        1 => {
            o.push((vec![s(0., 0., 1., 1., 0., 0, 0)], true));
            o.push((vec![s(0.08, 0.08, 0.84, 0.84, 0., 255, 255)], false)); o.push((vec![s(0.1, 0.1, 0.8, 0.8, 0., 2, 255)], false)); o.push((vec![s(0.18, 0.04, 0.64, 0.92, 0., 3, 255)], false));
            o.push((vec![s(0.12, 0.1, 0.76, 0.8, -4., 0, 2)], false)); o.push((vec![s(0.1, 0.1, 0.8, 0.8, 0., 6, 0)], false)); o.push((vec![s(0.1, 0.08, 0.8, 0.84, 0., 4, 255)], false));
            o.push((vec![s(0., 0.18, 1., 0.64, 0., 0, 0)], false)); o.push((vec![s(0.14, 0.14, 0.72, 0.72, 3., 0, 5)], false)); o.push((vec![s(0.1, 0.1, 0.8, 0.8, 0., 7, 4)], false)); o.push((vec![s(0.06, 0.12, 0.88, 0.76, 0., 0, 9)], false)); o.push((vec![s(0.1, 0.1, 0.8, 0.8, 0., 10, 0)], false));
        }
        2 => {
            o.push((vec![s(0.0, 0.02, 0.62, 0.56, -3., 0, 2), s(0.38, 0.44, 0.62, 0.54, 3., 0, 2)], false)); o.push((vec![s(0.0, 0.0, 0.6, 0.6, 0., 2, 255), s(0.42, 0.42, 0.56, 0.56, 0., 2, 255)], false));
            o.push((vec![s(0., 0.1, 0.48, 0.8, 0., 3, 255), s(0.52, 0.1, 0.48, 0.8, 0., 3, 255)], false)); o.push((vec![s(0., 0., 0.72, 0.62, 0., 255, 255), s(0.34, 0.5, 0.66, 0.5, 0., 255, 1)], false));
            o.push((vec![s(0.28, 0., 0.72, 0.62, 0., 255, 255), s(0., 0.5, 0.62, 0.5, 0., 255, 1)], false)); o.push((vec![s(0.02, 0.05, 0.58, 0.58, 0., 6, 0), s(0.42, 0.4, 0.56, 0.56, 0., 6, 0)], false));
        }
        3 => {
            o.push((vec![s(0., 0., 0.55, 0.55, 0., 2, 255), s(0.5, 0.28, 0.5, 0.5, 0., 2, 255), s(0.1, 0.56, 0.44, 0.44, 0., 2, 255)], false));
            o.push((vec![s(0., 0., 0.7, 0.56, 0., 255, 255), s(0.52, 0.34, 0.48, 0.36, 0., 255, 1), s(0.12, 0.62, 0.52, 0.38, 0., 255, 1)], false));
            o.push((vec![s(0.2, 0.0, 0.6, 0.62, 0., 3, 255), s(0., 0.6, 0.4, 0.4, 0., 2, 255), s(0.6, 0.6, 0.4, 0.4, 0., 2, 255)], false));
        }
        _ => {}
    }
    // hero photo that fills the page with a strip of small insets
    if (2..=6).contains(&n) {
        let k = nf - 1.0; let g = 0.025; let w = ((0.9 - g * (k - 1.0)) / k).min(0.34); let tot = w * k + g * (k - 1.0); let x0 = 0.5 - tot / 2.0;
        for (sh, y) in [(0u8, 0.68f32), (2, 0.7), (0, 0.06)] { let mut v = vec![s(0., 0., 1., 1., 0., 0, 0)]; for i in 0..n - 1 { v.push(s(x0 + i as f32 * (w + g), y, w, 0.26, 0., sh, 1)) } o.push((v, true)) }
        let h = ((0.9 - g * (k - 1.0)) / k).min(0.34); let tot = h * k + g * (k - 1.0); let y0 = 0.5 - tot / 2.0;
        for x in [0.05f32, 0.69] { let mut v = vec![s(0., 0., 1., 1., 0., 0, 0)]; for i in 0..n - 1 { v.push(s(x, y0 + i as f32 * (h + g), 0.26, h, 0., 0, 1)) } o.push((v, true)) }
        // hero on top and circles along the lower edge
        let mut v = vec![s(0., 0., 1., 0.68, 0., 255, 255)]; let w = (1.0 / k).min(0.36); for i in 0..n - 1 { v.push(s(0.5 + (i as f32 - (k - 1.0) / 2.0) * w * 1.02 - w / 2.0, 0.62, w, 0.36, 0., 2, 1)) } o.push((v, false));
    }
    if (2..=5).contains(&n) { // arches and leaves in a row
        for sh in [3u8, 9, 8] { let w = (1.0 - 0.03 * (nf - 1.0)) / nf; o.push(((0..n).map(|i| s(i as f32 * (w + 0.03), if i % 2 == 0 { 0.08 } else { 0.2 }, w, 0.72, 0., sh, 255)).collect(), false)) }
    }
    if (3..=12).contains(&n) { // scattered prints
        for var in 0..4u32 {
            let cols = ((nf).sqrt().ceil() as usize + (var as usize % 2) * (n > 4) as usize).min(4).max(2); let rows = n.div_ceil(cols); let mut v = vec![];
            for i in 0..n { let r = i / cols; let inrow = if r == rows - 1 { n - r * cols } else { cols }; let c = i % cols;
                let j = |k: u32| hash(i as u32 * 7 + var * 131 + k) - 0.5; let (cw, ch) = (1.0 / inrow as f32, 1.0 / rows as f32); let (w, h) = ((cw * 1.04).min(0.56), (ch * 1.02).min(0.56));
                v.push(s((c as f32 + 0.5) * cw - w / 2.0 + j(1) * 0.03, (r as f32 + 0.5) * ch - h / 2.0 + j(2) * 0.03, w, h, j(3) * [9., 14., 6., 11.][var as usize], 0, [2u8, 1, 5, 2][var as usize])) }
            o.push((v, false));
        }
    }
    if (4..=9).contains(&n) { // centre with a ring
        for sh in [2u8, 4, 12] { let k = nf - 1.0; let d = (3.1f32 * 0.36 * 2.0 / k * 0.52).clamp(0.2, 0.33); let mut v = vec![s(0.27, 0.27, 0.46, 0.46, 0., sh, 1)];
            for i in 0..n - 1 { let a = i as f32 / k * std::f32::consts::TAU - 1.5708; let r = 0.5 - d / 2.0; v.push(s(0.5 + a.cos() * r - d / 2.0, 0.5 + a.sin() * r - d / 2.0, d, d, 0., sh, 1)) } o.push((v, false)) }
    }
    if (3..=7).contains(&n) { // honeycomb
        let pos: &[(f32, f32)] = &[(0., 0.), (1., 0.), (0.5, 0.87), (-0.5, 0.87), (1.5, 0.87), (0., 1.74), (1., 1.74)]; let p = &pos[..n];
        let (x0, x1) = (p.iter().map(|q| q.0).fold(9., f32::min), p.iter().map(|q| q.0).fold(-9., f32::max)); let (y0, y1) = (p.iter().map(|q| q.1).fold(9., f32::min), p.iter().map(|q| q.1).fold(-9., f32::max));
        let u = (1.0 / (x1 - x0 + 1.0)).min(1.0 / (y1 - y0 + 1.15)); let (ox, oy) = (0.5 - (x1 - x0) * u / 2.0, 0.5 - (y1 - y0) * u / 2.0);
        for sh in [4u8, 2] { o.push((p.iter().map(|q| { let d = u * if sh == 4 { 1.1 } else { 0.96 }; s(ox + (q.0 - x0) * u - d / 2.0, oy + (q.1 - y0) * u - d / 2.0, d, d, 0., sh, 0) }).collect(), false)) }
        // descending staircase
        let w = 0.98 / (nf * 0.62 + 0.38); let h = (1.0 / (nf * 0.55 + 0.45)).min(0.6);
        for dir in [0, 1] { o.push(((0..n).map(|i| { let t = i as f32 / (nf - 1.0); let x = t * (1.0 - w); s(if dir == 0 { x } else { 1.0 - w - x }, t * (1.0 - h), w, h, 0., 255, 1) }).collect(), false)) }
    }
    o
}
pub fn hash(mut x: u32) -> f32 { x = x.wrapping_mul(0x9E3779B1) ^ 0x5bd1e995; x ^= x >> 15; x = x.wrapping_mul(0x85EBCA6B); x ^= x >> 13; x = x.wrapping_mul(0xC2B2AE35); x ^= x >> 16; (x & 0xffffff) as f32 / 16777216.0 }

/// All layouts for a number of photos (1..=12).
pub fn layouts(n: usize) -> &'static [Layout] {
    static L: OnceLock<Vec<Vec<Layout>>> = OnceLock::new();
    let v = L.get_or_init(|| (0..=MAXN).map(|n| {
        let mut o = vec![]; if n == 0 { return o; }
        if n > 1 {
            let d = if n <= 4 { 3 } else { 2 }; let mut t = trees(n, true, d); t.extend(trees(n, false, d));
            // keep trees whose cells are well proportioned on a square page
            let a = vec![1.35; n]; t.retain(|t| { let mut v = vec![]; place(t, &a, &mut 0, [0., 0., 1., 1.], 0.0, &mut v); v.iter().all(|s| (0.42..2.7).contains(&(s.w / s.h)) && s.w * s.h * n as f32 > 0.28) });
            let cap = 64; let st = (t.len() as f32 / cap as f32).max(1.0); let mut k = 0.0; while (k as usize) < t.len() { o.push(Layout { n, body: Body::Tree(t[k as usize].clone()), bleed: false }); k += st }
            // edge-to-edge versions of the first few
            let m = o.len(); for i in 0..m.min(12) { let mut l = o[i * m / m.min(12)].clone(); l.bleed = true; o.push(l) }
        }
        for (f, bleed) in free(n) { o.push(Layout { n, body: Body::Free(f), bleed }) }
        o
    }).collect());
    &v[n.min(MAXN)]
}
pub fn total() -> usize { (1..=MAXN).map(|n| layouts(n).len()).sum() }
/// Layout ids pack the photo count and index.
pub fn lid(n: usize, i: usize) -> u32 { (n as u32) << 16 | i as u32 }

pub struct Ph { pub id: i32, pub a: f32, pub face: Option<[f32; 4]> }
/// Solves slots (in mm) for the given photos inside `r`.
pub fn solve(l: &Layout, a: &[f32], r: [f32; 4], gap: f32) -> Vec<Slot> {
    match &l.body {
        Body::Tree(t) => { let mut v = vec![]; place(t, a, &mut 0, r, gap, &mut v); v }
        Body::Free(f) => f.iter().map(|q| {
            let mut q = Slot { x: r[0] + q.x * r[2], y: r[1] + q.y * r[3], w: q.w * r[2], h: q.h * r[3], ..*q };
            if matches!(q.shape, 2 | 4 | 5 | 6 | 10 | 11 | 12) { let d = q.w.min(q.h); q.x += (q.w - d) / 2.0; q.y += (q.h - d) / 2.0; q.w = d; q.h = d }
            q
        }).collect(),
    }
}
/// How badly a photo fits into a slot (0 = perfect).
pub fn misfit(s: &Slot, p: &Ph) -> f32 {
    let sa = s.w / s.h.max(0.1); let mut c = (sa / p.a).ln().abs();
    if let Some(f) = p.face { // visible fraction of each axis when cropped to cover
        let (vx, vy) = if sa > p.a { (1.0, p.a / sa) } else { (sa / p.a, 1.0) }; let k = if s.shape == 2 || s.shape == 4 || s.shape == 5 { 0.82 } else { 1.0 };
        c += ((f[2] - f[0]) - vx * k).max(0.0) * 3.0 + ((f[3] - f[1]) - vy * k).max(0.0) * 3.0;
    }
    c
}
/// Finds a good photo order for the layout; returns (order, cost).
pub fn assign(l: &Layout, ph: &[Ph], r: [f32; 4], gap: f32) -> (Vec<usize>, f32) {
    let n = ph.len(); let mut ord: Vec<usize> = (0..n).collect();
    let cost = |ord: &[usize]| { let a: Vec<f32> = ord.iter().map(|i| ph[*i].a).collect(); let v = solve(l, &a, r, gap); let tot = r[2] * r[3]; v.iter().zip(ord).map(|(s, i)| misfit(s, &ph[*i]) * (0.5 + 0.5 * n as f32 * s.w * s.h / tot)).sum::<f32>() / n as f32 };
    let mut best = cost(&ord);
    for _ in 0..2 { let mut ch = false; for i in 0..n { for j in i + 1..n { ord.swap(i, j); let c = cost(&ord); if c < best - 0.01 { best = c; ch = true } else { ord.swap(i, j) } } } if !ch { break; } }
    (ord, best)
}
/// Pan values that keep faces inside the visible crop.
pub fn focus(p: &Ph, sa: f32) -> (f32, f32) {
    let (vx, vy) = if sa > p.a { (1.0, p.a / sa) } else { (sa / p.a, 1.0) };
    let (cx, cy) = match p.face { Some(f) => ((f[0] + f[2]) / 2.0, (f[1] * 0.45 + f[3] * 0.55) + if vy < 0.9 { 0.04 } else { 0.0 }), None => (0.5, 0.45) };
    let q = |c: f32, v: f32| if v > 0.999 { 0.5 } else { ((c - v / 2.0) / (1.0 - v)).clamp(0.0, 1.0) };
    (q(cx, vx), q(cy, vy))
}
