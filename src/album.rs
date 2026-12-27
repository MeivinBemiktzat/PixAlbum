//! Automatic album construction: photo choice, pagination, composition and decoration.
use crate::layout::*;
use crate::model::*;
use crate::themes::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Match { Any, All, Only }
#[derive(Clone, Debug)]
pub struct Section { pub kind: String, pub title: String, pub people: Vec<u32>, pub mode: Match, pub pages: usize, pub per: usize, pub range: Option<(i64, i64)>, pub theme: Option<u16>, pub ids: Option<Vec<usize>> }
impl Default for Section { fn default() -> Self { Section { kind: "mixed".into(), title: String::new(), people: vec![], mode: Match::Any, pages: 1, per: 0, range: None, theme: None, ids: None } } }
#[derive(Clone, Debug, Default)]
pub struct Spec { pub title: String, pub subtitle: String, pub theme: Option<u16>, pub per: usize, pub sections: Vec<Section>, pub notes: Vec<String> }
pub const SIZES: [(&str, f32, f32); 11] = [("ריבוע 20×20 ס״מ", 200., 200.), ("ריבוע 25×25 ס״מ", 250., 250.), ("ריבוע 30×30 ס״מ", 300., 300.), ("A4 לרוחב", 297., 210.), ("A4 לאורך", 210., 297.), ("A5 לרוחב", 210., 148.), ("A5 לאורך", 148., 210.), ("30×20 ס״מ לרוחב", 300., 200.), ("20×30 ס״מ לאורך", 200., 300.), ("40×30 ס״מ לרוחב", 400., 300.), ("A3 לרוחב", 420., 297.)];

pub fn photo_item(s: &Slot, ph: &Ph, t: &Theme, k: usize) -> Item {
    let shape = if s.shape == 255 { t.shapes[k % t.shapes.len()] } else { s.shape };
    // shapes that need a square cell only when the cell is close to one
    let sa = s.w / s.h; let shape = if matches!(shape, 2 | 4 | 7 | 10 | 12) && s.shape == 255 && !(0.8..1.25).contains(&sa) || shape == 3 && s.shape == 255 && sa > 0.95 { if t.shapes.contains(&1) { 1 } else { 0 } } else { shape };
    let mut frame = if s.frame == 255 { t.frame } else { s.frame };
    if shape != 0 && matches!(frame, 2 | 5 | 6 | 7) { frame = 1 }
    let (px, py) = focus(ph, inner_aspect(s.w, s.h, frame));
    let fcol = if matches!(frame, 3 | 4 | 8) { t.accent } else { 0xffffffff };
    Item { x: s.x, y: s.y, w: s.w, h: s.h, rot: s.rot, op: 1.0, shadow: t.shadow || s.rot != 0.0 || frame == 2, k: Kind::Photo { ph: ph.id, shape, frame, fcol, zoom: 1.0, px, py, filter: t.filter, flip: false } }
}
/// Border widths (left/right, top, bottom) in mm for a frame around a w×h item.
pub fn frame_inset(w: f32, h: f32, frame: u8) -> (f32, f32, f32) {
    let m = w.min(h);
    match frame { 1 => { let b = (m * 0.03).clamp(1.0, 4.0); (b, b, b) } 2 => { let b = (m * 0.05).clamp(1.5, 6.0); (b, b, b * 3.2) } 5 => { let b = (m * 0.035).clamp(1.0, 4.0); (b, b, b) } 6 => { let b = (m * 0.025).clamp(0.8, 3.0); (b, b, b) } 7 => (0.8, (h * 0.11).min(9.0), (h * 0.11).min(9.0)), 9 => { let b = (m * 0.09).clamp(2.0, 14.0); (b, b, b) } 4 => { let b = (m * 0.03).clamp(1.2, 3.5); (b, b, b) } _ => (0., 0., 0.) }
}
pub fn inner_aspect(w: f32, h: f32, frame: u8) -> f32 { let (a, b, c) = frame_inset(w, h, frame); ((w - 2. * a) / (h - b - c).max(1.0)).max(0.05) }
pub fn text(x: f32, y: f32, w: f32, h: f32, s: &str, font: u8, size: f32, col: u32) -> Item { Item { x, y, w, h, rot: 0., op: 1., shadow: false, k: Kind::Text { s: s.into(), font, size, col, align: 1, bold: false, back: 0 } } }
pub fn ph_of(p: &Project, i: usize) -> Ph { let f = &p.photos[i]; Ph { id: i as i32, a: f.aspect(), face: f.face_box() } }
/// Lines a title needs so that it fits the width.
fn fit(s: &str, w: f32, size: f32) -> f32 { let n = s.chars().count().max(1) as f32; size.min(w / (n * 0.52)) }

/// Builds the items of one page. `pos`: 0 no title, 1 top, 2 bottom, 3 side.
#[allow(clippy::too_many_arguments)]
pub fn compose(w: f32, h: f32, l: &Layout, ph: &[Ph], t: &Theme, title: &str, pos: u8, bgcol: u32, seed: u32) -> Vec<Item> {
    let u = w.min(h); let has = !title.is_empty() && pos > 0; let m = if l.bleed { 0.0 } else { t.margin.max(if has { 10.0 } else { 0.0 }) * u / 300.0 * 1.15 };
    let gap = if l.bleed && matches!(l.body, Body::Tree(_)) { 1.2 } else { t.gap * u / 300.0 * 1.2 };
    let band = u * 0.115; let mut r = [m, m, w - 2. * m, h - 2. * m]; let mut tx = None;
    if has { let free = matches!(l.body, Body::Free(_));
        if l.bleed && free { tx = Some((w * 0.12, if l_top(l) { h * 0.8 } else { h * 0.07 }, w * 0.76, band)) }
        else { let mm = m.max(u * 0.04); match pos { 2 => { r = [m, m, w - 2. * m, h - m - mm - band]; tx = Some((mm, h - mm * 0.8 - band, w - 2. * mm, band)) } _ => { r = [m, mm + band, w - 2. * m, h - m - mm - band]; tx = Some((mm, mm * 0.7, w - 2. * mm, band)) } } } }
    let (ord, _) = assign(l, ph, r, gap); let a: Vec<f32> = ord.iter().map(|i| ph[*i].a).collect();
    let mut v = vec![]; let k0 = seed as usize;
    for (i, s) in solve(l, &a, r, gap).iter().enumerate() { let mut s = *s; if l.bleed && matches!(l.body, Body::Tree(_)) { s.shape = 0; s.frame = 0 } v.push(photo_item(&s, &ph[ord[i]], t, if matches!(l.body, Body::Tree(_)) { k0 } else { k0 + i })); if l.bleed { if let Some(q) = v.last_mut() { if s.frame == 0 { q.shadow = false } } } }
    if let Some((x, y, tw, th)) = tx {
        let over = l.bleed && matches!(l.body, Body::Free(_)); let size = fit(title, tw * 0.94, u * 0.062);
        let mut it = text(x, y, tw, th, title, t.tf, size, if over { 0xffffffff } else { readable(t, bgcol) });
        if over { if let Kind::Text { back, .. } = &mut it.k { *back = 0x8c1a1a1a } let n = title.chars().count() as f32 * size * 0.56 + 14.0; it.w = n.min(tw); it.x = w / 2. - it.w / 2.; it.h = size * 1.6 }
        else if t.group != 1 && title.chars().count() < 26 { let lw = u * 0.16; let ly = y + th * 0.93; v.push(Item { x: w / 2. - lw / 2., y: ly, w: lw, h: 1.0, rot: 0., op: 0.9, shadow: false, k: Kind::Rect { col: t.accent, shape: 0, line: 0. } }) }
        v.push(it);
    }
    v
}
fn l_top(l: &Layout) -> bool { if let Body::Free(f) = &l.body { f.get(1).is_some_and(|s| s.y < 0.3) } else { false } }

fn overlap(a: [f32; 4], b: [f32; 4]) -> f32 { let w = (a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]); let h = (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]); if w <= 0. || h <= 0. { 0. } else { w * h / (a[2] * a[3]) } }
pub fn sticker(x: f32, y: f32, w: f32, h: f32, rot: f32, a: &str, flip: bool) -> Item { Item { x, y, w, h, rot, op: 1., shadow: false, k: Kind::Sticker { asset: format!("{a}.png"), tint: 0, flip } } }
/// Adds stickers and corner ornaments where they do not cover faces or titles.
pub fn decorate(p: &Project, items: &mut Vec<Item>, w: f32, h: f32, t: &Theme, seed: u32, amount: u8) {
    let u = w.min(h); let r = |k: u32| hash(seed.wrapping_mul(7919).wrapping_add(k));
    if amount == 0 { return; }
    let bleed = items.first().is_some_and(|i| i.w > w * 0.97 && i.h > h * 0.97 && matches!(i.k, Kind::Photo { .. }));
    if t.corner > 0 && !bleed && seed % 2 == 0 { let z = u * 0.13; let o = u * 0.018; let a = format!("ornaments/{:02}", t.corner);
        let mut c = vec![]; for (x, y, rot) in [(o, o, 0.), (w - z - o, o, 90.), (w - z - o, h - z - o, 180.), (o, h - z - o, 270.)] { let b = [x, y, z, z]; if items.iter().all(|i| overlap(b, [i.x, i.y, i.w, i.h]) < 0.22) { c.push(sticker(x, y, z, z, rot, &a, false)) } } if c.len() == 4 { items.extend(c) } }
    if t.st.is_empty() || bleed { return; }
    // zones that must stay clear: faces and text
    let mut keep: Vec<[f32; 4]> = vec![];
    for i in items.iter() { match &i.k { Kind::Text { .. } => keep.push([i.x, i.y, i.w, i.h]), Kind::Photo { ph, frame, zoom, px, py, .. } if *ph >= 0 => {
        if let Some(q) = p.photos.get(*ph as usize) { let sa = inner_aspect(i.w, i.h, *frame); let (vx, vy) = if sa > q.aspect() { (1. / zoom, q.aspect() / sa / zoom) } else { (sa / q.aspect() / zoom, 1. / zoom) };
            for f in &q.faces { let (fx, fy) = ((f.r[0] - (1. - vx) * px) / vx, (f.r[1] - (1. - vy) * py) / vy); let (fw, fh) = (f.r[2] / vx * i.w, f.r[3] / vy * i.h); keep.push([i.x + fx * i.w - fw * 0.15, i.y + fy * i.h - fh * 0.3, fw * 1.3, fh * 1.5]) } } } _ => {} } }
    let want = (t.dens as u32 * amount as u32).div_ceil(2); let mut placed: Vec<[f32; 4]> = vec![]; let mut n = 0; let first = (r(1) * t.st.len() as f32) as usize; let wide = |s: &str| s.starts_with("ornaments");
    let mut cands: Vec<(f32, f32)> = vec![(0.94, 0.94), (0.06, 0.94), (0.06, 0.06), (0.94, 0.06), (0.5, 0.965), (0.035, 0.5), (0.965, 0.5), (0.27, 0.96), (0.73, 0.96), (0.73, 0.04), (0.27, 0.04)];
    for i in (1..4).rev() { cands.swap(i, (r(20 + i as u32) * (i + 1) as f32) as usize) }
    for e in 0..40 { cands.push((0.06 + r(100 + e * 2) * 0.88, 0.06 + r(101 + e * 2) * 0.88)) }
    for (ci, (cx, cy)) in cands.into_iter().enumerate() {
        if n >= want { break; } let a = t.st[(first + n as usize) % t.st.len()];
        let (sw, sh) = if wide(a) { (u * 0.24, u * 0.085) } else { let z = u * (0.115 + r(40 + n) * 0.06); (z, z) };
        if wide(a) && !(0.4..0.6).contains(&cx) { continue; }
        let x = (cx * w - sw / 2.).clamp(u * 0.008, w - sw - u * 0.008); let y = (cy * h - sh / 2.).clamp(u * 0.008, h - sh - u * 0.008); let b = [x, y, sw, sh];
        if keep.iter().chain(&placed).any(|k| overlap(b, *k) > 0.0) { continue; }
        let cover: f32 = items.iter().filter(|i| matches!(i.k, Kind::Photo { .. })).map(|i| overlap(b, [i.x, i.y, i.w, i.h])).sum(); if cover > if wide(a) { 0.02 } else if ci < 11 { 0.5 } else { 0.12 } { continue; }
        items.push(sticker(x, y, sw, sh, if wide(a) { 0. } else { (r(60 + n) - 0.5) * 26. }, a, cx > 0.5 && !wide(a) && !a.starts_with("nature/08"))); placed.push(b); n += 1;
    }
}
/// Picks a layout for the photos: good fit, and different from the recently used ones.
pub fn choose(w: f32, h: f32, ph: &[Ph], t: &Theme, seed: u32, recent: &[u32], title: bool) -> usize {
    let n = ph.len(); let ls = layouts(n); let u = w.min(h); let m = t.margin * u / 300.; let top = if title { u * 0.12 } else { 0. };
    let mut best = (f32::MAX, 0);
    for (i, l) in ls.iter().enumerate() {
        let tree = matches!(l.body, Body::Tree(_)); let r = if l.bleed { [0., 0., w, h] } else { [m, m + top, w - 2. * m, h - 2. * m - top] };
        let (_, c) = assign(l, ph, r, t.gap); let mut c = c * 2.0;
        let j = hash(seed.wrapping_mul(31).wrapping_add(i as u32 * 101)); c += j * 0.55;
        // style preference between grids and free compositions
        let f = hash(seed.wrapping_mul(17)) < t.free; if f == tree { c += 0.6 }
        if l.bleed { c += if title && tree { 1.0 } else if t.margin == 0.0 { -0.1 } else { 0.45 } }
        if recent.contains(&lid(n, i)) { c += 1.0 }
        if let Body::Free(fs) = &l.body {
            if fs.iter().any(|s| s.rot != 0.) && t.group == 1 { c += 0.7 }
            if l.bleed && n > 1 { // insets must not hide faces of the hero
                if let Some(q) = ph.iter().map(|p| p.face).next().flatten() { let hero = [q[0], q[1], q[2] - q[0], q[3] - q[1]]; for s in &fs[1..] { if overlap([s.x, s.y, s.w, s.h], hero) > 0. { c += 1.2 } } } }
        }
        if c < best.0 { best = (c, i) }
    }
    best.1
}
pub fn pick_bg(t: &Theme, k: usize, seed: u32) -> Bg { let b = t.bgs[k % t.bgs.len()]; Bg { kind: b.0, c: b.1, seed, photo: -1 } }
/// Makes one full page.
#[allow(clippy::too_many_arguments)]
pub fn make_page(p: &Project, w: f32, h: f32, ids: &[usize], th: u16, title: &str, bg: Bg, seed: u32, recent: &mut Vec<u32>, amount: u8, tag: &str) -> Page {
    let t = theme(th); let ph: Vec<Ph> = ids.iter().take(MAXN).map(|i| ph_of(p, *i)).collect();
    if ph.is_empty() { return Page { bg, items: vec![], layout: 0, theme: th, tag: tag.into(), rev: new_rev() }; }
    let i = choose(w, h, &ph, t, seed, recent, !title.is_empty()); let id = lid(ph.len(), i); recent.push(id); if recent.len() > 7 { recent.remove(0); }
    let pos = if title.is_empty() { 0 } else if hash(seed + 5) < 0.75 { 1 } else { 2 };
    let mut items = compose(w, h, &layouts(ph.len())[i], &ph, t, title, pos, bg.c[0], seed); decorate(p, &mut items, w, h, t, seed, amount);
    Page { bg, items, layout: id, theme: th, tag: tag.into(), rev: new_rev() }
}
/// Replaces the arrangement of an existing page, keeping its photos, titles and stickers.
pub fn relayout(p: &Project, pg: &mut Page, w: f32, h: f32, n: usize, li: usize, seed: u32) {
    let t = theme(pg.theme); let mut ids: Vec<Ph> = pg.photos().into_iter().map(|i| if i >= 0 && (i as usize) < p.photos.len() { ph_of(p, i as usize) } else { Ph { id: -1, a: 1.4, face: None } }).collect();
    while ids.len() < n { ids.push(Ph { id: -1, a: 1.4, face: None }) } ids.truncate(n); let Some(l) = layouts(n).get(li) else { return };
    let mut title = String::new(); let mut keep = vec![]; let mut got = false;
    for i in &pg.items { match &i.k { Kind::Text { s, .. } if !got => { title = s.clone(); got = true } Kind::Photo { .. } => {} Kind::Rect { .. } if i.h < 2. => {} _ => keep.push(i.clone()) } }
    let mut v = compose(w, h, l, &ids, t, &title, if title.is_empty() { 0 } else { 1 }, pg.bg.c[0], seed); v.extend(keep); pg.items = v; pg.layout = lid(n, li); pg.touch();
}
/// Restyles a page: new background, frames, fonts and stickers.
pub fn restyle(p: &Project, pg: &mut Page, w: f32, h: f32, th: u16, k: usize, seed: u32, amount: u8) {
    let t = theme(th); pg.theme = th; if pg.tag != "cover" || pg.bg.photo < 0 { pg.bg = pick_bg(t, k, seed) }
    pg.items.retain(|i| !matches!(i.k, Kind::Sticker { .. }));
    let bleed = pg.items.first().is_some_and(|i| i.w > w * 0.97); let mut n = 0;
    for i in &mut pg.items { match &mut i.k {
        Kind::Photo { frame, fcol, shape, filter, .. } => { *filter = t.filter; if !(bleed && n == 0) && i.rot == 0. { if !matches!(*shape, 2 | 4 | 6) { let s = t.shapes[seed as usize % t.shapes.len()]; *shape = if s == 1 || s == 0 { s } else { *shape } } *frame = if *shape != 0 && matches!(t.frame, 2 | 5 | 6 | 7) { 1 } else { t.frame }; i.shadow = t.shadow } *fcol = if matches!(*frame, 3 | 4 | 8) { t.accent } else { 0xffffffff }; n += 1 }
        Kind::Text { font, col, back, size, .. } => { *font = t.tf; if *back == 0 { *col = readable(t, pg.bg.c[0]) } let _ = size; }
        Kind::Rect { col, .. } => if i.h < 2. { *col = t.accent }, _ => {} } }
    decorate(p, &mut pg.items, w, h, t, seed, amount); pg.touch();
}

fn cover(p: &Project, w: f32, h: f32, ids: &[usize], th: u16, title: &str, sub: &str, seed: u32, back: bool) -> Page {
    let t = theme(th); let u = w.min(h); let bg = pick_bg(t, 0, seed); let col = readable(t, bg.c[0]); let mut v = vec![]; let first = ids.first().map(|i| ph_of(p, *i));
    let slot = |x: f32, y: f32, w: f32, h: f32, shape: u8, frame: u8| Slot { x, y, w, h, rot: 0., shape, frame };
    let size = fit(title, w * 0.8, u * 0.105); let var = if back { 9 } else { match (&first, t.group) { (None, _) => 8, (Some(f), 1) if f.a < 1.9 => 0, (Some(f), _) => { let v = 1 + (seed % 4) as u8; let bad = |a: f32| misfit(&Slot { w: a, h: 1., shape: 2, ..Default::default() }, f) > 1.0; if v == 3 && bad(1.0) || v == 1 && bad(0.8) { 2 } else { v } } } };
    let sub_size = (size * 0.4).min(u * 0.034).max(u * 0.02);
    match var {
        0 => { let f = first.as_ref().unwrap(); let mut i = photo_item(&slot(0., 0., w, h, 0, 0), f, t, 0); i.shadow = false; v.push(i); let y = h * 0.74; v.push(Item { x: 0., y, w, h: h - y, rot: 0., op: 0.62, shadow: false, k: Kind::Rect { col: 0xff141414, shape: 0, line: 0. } }); v.push(text(w * 0.06, y + h * 0.03, w * 0.88, h * 0.13, title, t.tf, size, 0xffffffff)); if !sub.is_empty() { v.push(text(w * 0.1, y + h * 0.16, w * 0.8, h * 0.06, sub, t.bf, sub_size, 0xffeeeeee)) } }
        1 => { let f = first.as_ref().unwrap(); let (sw, sh) = (u * 0.56, u * 0.62); v.push(photo_item(&slot(w / 2. - sw / 2., h * 0.09, sw, sh, 3, if t.frame == 0 { 1 } else { 4 }), f, t, 0)); let y = h * 0.09 + sh + h * 0.03; v.push(text(w * 0.08, y, w * 0.84, h * 0.12, title, t.tf, size * 0.92, col)); if !sub.is_empty() { v.push(text(w * 0.1, y + h * 0.125, w * 0.8, h * 0.05, sub, t.bf, sub_size, col)) } }
        2 => { let f = first.as_ref().unwrap(); let (sw, sh) = if f.a > 1. { (w * 0.74, (w * 0.74 / f.a).min(h * 0.58)) } else { ((h * 0.6 * f.a).min(w * 0.7), h * 0.6) }; v.push(text(w * 0.08, h * 0.08, w * 0.84, h * 0.13, title, t.tf, size, col)); if !sub.is_empty() { v.push(text(w * 0.1, h * 0.205, w * 0.8, h * 0.05, sub, t.bf, sub_size, col)) } let y = h * 0.29; v.push(photo_item(&slot(w / 2. - sw / 2., y + (h * 0.62 - sh) / 2., sw, sh, 0, if t.frame == 0 { 1 } else { t.frame }), f, t, 0)) }
        3 => { let f = first.as_ref().unwrap(); let d = u * 0.6; v.push(Item { x: w / 2. - d * 0.53, y: h * 0.1 - d * 0.03, w: d * 1.06, h: d * 1.06, rot: 0., op: 1., shadow: false, k: Kind::Rect { col: t.accent, shape: 2, line: u * 0.004 } }); v.push(photo_item(&slot(w / 2. - d / 2., h * 0.1, d, d, 2, 1), f, t, 0)); let y = h * 0.1 + d * 1.05 + h * 0.015; v.push(text(w * 0.08, y, w * 0.84, h * 0.13, title, t.tf, size * 0.92, col)); if !sub.is_empty() { v.push(text(w * 0.1, y + h * 0.13, w * 0.8, h * 0.05, sub, t.bf, sub_size, col)) } }
        4 => { let ph: Vec<Ph> = ids.iter().take(4).map(|i| ph_of(p, *i)).collect(); let l = &layouts(ph.len())[0]; let m = u * 0.06; let r = [m, m, w - 2. * m, h * 0.66]; let a: Vec<f32> = ph.iter().map(|x| x.a).collect(); for (i, s) in solve(l, &a, r, u * 0.014).iter().enumerate() { let mut s = *s; s.shape = if s.shape == 255 { 0 } else { s.shape }; v.push(photo_item(&s, &ph[i], t, 0)) } v.push(text(w * 0.08, h * 0.755, w * 0.84, h * 0.13, title, t.tf, size, col)); if !sub.is_empty() { v.push(text(w * 0.1, h * 0.885, w * 0.8, h * 0.05, sub, t.bf, sub_size, col)) } }
        9 => { if let Some(f) = &first { let d = u * 0.36; v.push(photo_item(&slot(w / 2. - d / 2., h * 0.27, d, d, 2, 1), f, t, 0)) } v.push(text(w * 0.1, h * 0.68, w * 0.8, h * 0.1, title, t.tf, fit(title, w * 0.7, u * 0.055), col)) }
        _ => { v.push(text(w * 0.08, h * 0.38, w * 0.84, h * 0.16, title, t.tf, size * 1.1, col)); if !sub.is_empty() { v.push(text(w * 0.1, h * 0.55, w * 0.8, h * 0.06, sub, t.bf, sub_size, col)) } }
    }
    decorate(p, &mut v, w, h, t, seed & !1, 2);
    Page { bg, items: v, layout: 0, theme: th, tag: if back { "back" } else { "cover" }.into(), rev: new_rev() }
}

fn cands(p: &Project, s: &Section, used: &[u8]) -> Vec<usize> {
    if let Some(ids) = &s.ids { return ids.clone(); }
    let vis = |i: usize| p.in_photo(i);
    let mut v: Vec<(f32, usize)> = (0..p.photos.len()).filter(|i| p.photos[*i].sel && !p.photos[*i].gone && used[*i] == 0).filter_map(|i| {
        let f = &p.photos[i]; if let Some((a, b)) = s.range { if f.time < a || f.time >= b { return None; } }
        let mut sc = f.score + if f.user > 0 { 25. } else { 0. }; let q = vis(i);
        if !s.people.is_empty() {
            let hit = s.people.iter().filter(|x| q.contains(x)).count(); let others = q.iter().filter(|x| !s.people.contains(x)).count() as f32; let unk = f.faces.iter().filter(|f| f.person == 0).count() as f32;
            match s.mode { Match::Any => if hit == 0 { return None }, Match::All => if hit < s.people.len() { return None }, Match::Only => if hit == 0 || others > 0. { return None } }
            sc += hit as f32 * 6. - others * if s.kind == "person" { 9. } else { 4. } - unk * 2.;
            if s.kind == "person" { let z = f.faces.iter().filter(|f| s.people.contains(&f.person)).map(|f| f.r[2] * f.r[3]).fold(0., f32::max); sc += (z.sqrt() * 40.).min(16.) }
        } else if s.kind == "group" { if f.faces.len() < 3 { return None; } sc += f.faces.len().min(12) as f32 * 4. }
        Some((sc, i)) }).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0)); v.into_iter().map(|x| x.1).collect()
}
/// Executes a plan. Returns the album and notes about anything that could not be done exactly.
pub fn build(p: &Project, spec: &Spec, w: f32, h: f32, base: u16, seed: u32, amount: u8) -> (Album, Vec<String>) {
    let mut notes = spec.notes.clone(); let mut used = vec![0u8; p.photos.len()]; let base = spec.theme.unwrap_or(base); let mut pages: Vec<Page> = vec![]; let mut recent = vec![]; let title = if spec.title.is_empty() { p.name.clone() } else { spec.title.clone() };
    const PAT: [usize; 8] = [4, 3, 5, 2, 4, 6, 1, 3]; let mut pi = seed as usize % 3;
    // reserve photos for the specific sections first so that general ones do not take them
    let ns = spec.sections.len(); let mut order: Vec<usize> = (0..ns).collect();
    let spc = |s: &Section| if s.ids.is_some() { 0 } else if s.people.len() > 1 && s.mode == Match::All { 1 } else if !s.people.is_empty() { 2 } else if s.kind == "group" || s.kind == "opening" || s.kind == "cover" { 3 } else if s.range.is_some() { 4 } else { 5 };
    order.sort_by_key(|i| spc(&spec.sections[*i])); let mut got: Vec<Vec<Vec<usize>>> = vec![vec![]; ns];
    // people requested in several sections share their photos fairly
    let mut demand: std::collections::HashMap<u32, usize> = Default::default(); for s in &spec.sections { for q in &s.people { *demand.entry(*q).or_default() += s.pages.max(1) } }
    for &i in &order {
        let s = &spec.sections[i]; let np = s.pages.clamp(1, 60); let mut c = cands(p, s, &used);
        if c.is_empty() && s.kind == "closing" { got[i].push(vec![]); continue; }
        if c.is_empty() { // fall back to photos that already appear elsewhere rather than leaving a page empty
            let z = vec![0u8; p.photos.len()]; c = cands(p, s, &z); if s.kind == "group" || s.kind == "opening" { if c.is_empty() { c = cands(p, &Section { kind: "mixed".into(), ..Default::default() }, &used) } }
            if c.is_empty() { notes.push(format!("לא נמצאו תמונות מתאימות עבור \"{}\", ולכן העמוד לא נוצר", if s.title.is_empty() { "מקטע ללא כותרת" } else { &s.title })); continue; } }
        let single = matches!(s.kind.as_str(), "cover" | "closing"); let mut sizes: Vec<usize> = (0..np).map(|_| { pi += 1; if s.per > 0 { s.per } else if spec.per > 0 { spec.per } else if s.kind == "cover" { 4 } else if s.kind == "closing" { 1 } else if s.kind == "opening" { [1, 3, 2][seed as usize % 3] } else { PAT[pi % 8] } }.min(MAXN)).collect();
        let mut avail = c.len();
        if s.people.len() == 1 && s.kind == "person" { let d = demand[&s.people[0]].max(1); if d > np { avail = (avail * np).div_ceil(d) } }
        while sizes.iter().sum::<usize>() > avail && sizes.iter().any(|x| *x > 1) { let m = (0..np).max_by_key(|k| sizes[*k]).unwrap(); sizes[m] -= 1 }
        if s.per > 0 && c.len() < s.per * np && !single { notes.push(format!("ב\"{}\" היו פחות תמונות מהמבוקש ({} מתוך {})", s.title, c.len(), s.per * np)) }
        let need: usize = sizes.iter().sum(); let mut take: Vec<usize> = c.into_iter().take(need).collect(); if take.len() < np && !single { notes.push(format!("ב\"{}\" נוצרו {} עמודים במקום {} כי אין די תמונות", s.title, take.len(), np)) }
        if s.kind != "cover" { for x in &take { used[*x] = 1 } take.sort_by_key(|x| p.photos[*x].time) }
        let mut it = take.into_iter(); for z in sizes { let g: Vec<usize> = it.by_ref().take(z).collect(); if !g.is_empty() { got[i].push(g) } }
    }
    for (i, s) in spec.sections.iter().enumerate() {
        let th = s.theme.unwrap_or(base); let t = theme(th);
        for (k, g) in got[i].iter().enumerate() {
            let sd = seed.wrapping_add(pages.len() as u32 * 53 + 7);
            if s.kind == "cover" { pages.push(cover(p, w, h, g, th, &title, &spec.subtitle, sd, false)); continue; }
            if s.kind == "closing" { pages.push(cover(p, w, h, g, th, if s.title.is_empty() { "תודה שדפדפתם" } else { &s.title }, "", sd, true)); continue; }
            // both pages of a spread share one background
            let spread = pages.len().div_ceil(2); let bg = pick_bg(t, spread, seed.wrapping_add(spread as u32 * 11));
            let tag = if s.title.is_empty() { s.kind.clone() } else { s.title.clone() };
            pages.push(make_page(p, w, h, g, th, if k == 0 { &s.title } else { "" }, bg, sd, &mut recent, amount, &tag));
        }
    }
    (Album { title, w, h, theme: base, pages }, notes)
}
/// The default plan when no instructions were given.
pub fn auto_spec(p: &Project, target: usize) -> Spec {
    let sel: Vec<usize> = (0..p.photos.len()).filter(|i| p.photos[*i].sel && !p.photos[*i].gone).collect(); let mut s = Spec { title: p.name.clone(), ..Default::default() };
    let sec = |k: &str| Section { kind: k.into(), ..Default::default() }; s.sections.push(sec("cover"));
    let total = if target > 0 { target.saturating_sub(2).max(1) } else { (sel.len() as f32 / 3.6).ceil().clamp(2., 78.) as usize }; let mut left = total;
    if sel.iter().any(|i| p.photos[*i].faces.len() >= 3) && left > 2 { s.sections.push(Section { title: "המשפחה שלנו".into(), ..sec("group") }); left -= 1 }
    let ppl: Vec<&Person> = p.people.iter().filter(|q| !q.hidden && !q.name.is_empty() && p.person_photos(q.id).iter().filter(|i| p.photos[**i].sel).count() >= 3).take((left / 3).min(8)).collect();
    for q in &ppl { s.sections.push(Section { title: q.name.clone(), people: vec![q.id], ..sec("person") }); left -= 1 }
    let ev: Vec<Vec<usize>> = p.events(&sel).into_iter().filter(|e| p.photos[e[0]].time > 0 && e.len() >= 3).collect();
    if (2..=left.max(1)).contains(&ev.len()) { let tot: usize = ev.iter().map(|e| e.len()).sum(); let mut give = left; for (i, e) in ev.iter().enumerate() { let rem = ev.len() - i - 1; let n = ((e.len() * left) as f32 / tot as f32).round().max(1.) as usize; let n = n.min(give.saturating_sub(rem)).max(1); give = give.saturating_sub(n); let t0 = p.photos[e[0]].time; s.sections.push(Section { title: crate::img::month_str(t0), pages: n, range: Some((t0, p.photos[*e.last().unwrap()].time + 1)), ..sec("event") }) } }
    else if left > 0 { s.sections.push(Section { title: String::new(), pages: left, ..sec("mixed") }) }
    // consecutive events in one month share the title
    let mut prev = String::new(); for q in &mut s.sections { if q.kind == "event" { if q.title == prev { q.title.clear() } else { prev = q.title.clone() } } }
    s.sections.push(sec("closing")); s
}
