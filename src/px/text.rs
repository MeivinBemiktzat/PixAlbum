//! Hebrew text layout: bidirectional order, line breaking, shaping and hit testing.
use crate::gfx::{r, R};
use crate::themes::FONTS;
use rustybuzz::ttf_parser::{GlyphId, OutlineBuilder};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use tiny_skia::PathBuilder;
use unicode_bidi::{BidiInfo, Level};

type Outline = Option<Arc<tiny_skia::Path>>;
pub struct Font { face: rustybuzz::Face<'static>, asc: f32, desc: f32, gap: f32, glyphs: Mutex<HashMap<(u16, bool), Outline>> }
pub struct Fonts { list: Vec<Font>, fam: Vec<Vec<(u16, usize)>>, sys: Mutex<HashMap<char, Option<&'static Font>>> }
static FONTS_: OnceLock<Fonts> = OnceLock::new();
struct Pen(PathBuilder);
impl OutlineBuilder for Pen { fn move_to(&mut self, x: f32, y: f32) { self.0.move_to(x, -y) } fn line_to(&mut self, x: f32, y: f32) { self.0.line_to(x, -y) } fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) { self.0.quad_to(a, -b, x, -y) } fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) { self.0.cubic_to(a, -b, c, -d, x, -y) } fn close(&mut self) { self.0.close() } }
impl Font {
    fn new(d: Vec<u8>, i: u32) -> Option<Font> {
        let d: &'static [u8] = Box::leak(d.into_boxed_slice()); let face = rustybuzz::Face::from_slice(d, i)?; let u = face.units_per_em() as f32; let t = face.tables(); let (ha, hd, hg) = (t.hhea.ascender as f32, -t.hhea.descender as f32, t.hhea.line_gap as f32);
        // the same line metrics as DirectWrite, so albums look alike on every system
        let (asc, desc, gap) = match t.os2 { Some(o) if o.use_typographic_metrics() => (o.typographic_ascender() as f32, -o.typographic_descender() as f32, o.typographic_line_gap() as f32), Some(o) if o.windows_ascender() != 0 => { let (a, b) = (o.windows_ascender() as f32, -(o.windows_descender() as f32)); (a, b.abs(), (ha + hd + hg - a - b.abs()).max(0.)) } _ => (ha, hd, hg) };
        Some(Font { asc: asc / u, desc: desc / u, gap: gap / u, face, glyphs: Mutex::new(HashMap::new()) }) }
    fn has(&self, c: char) -> bool { self.face.glyph_index(c).is_some() }
    /// Glyph shape in font units with y pointing down. `fat` thickens a font that has no bold version.
    fn outline(&self, g: u16, fat: bool) -> Outline {
        if let Some(o) = self.glyphs.lock().unwrap().get(&(g, fat)) { return o.clone(); } let mut p = Pen(PathBuilder::new()); let o = self.face.outline_glyph(GlyphId(g), &mut p).and_then(|_| p.0.finish());
        let o = if fat { o.and_then(|a| { let st = tiny_skia::Stroke { width: self.face.units_per_em() as f32 * 0.032, line_join: tiny_skia::LineJoin::Round, ..Default::default() }; let mut b = PathBuilder::new(); b.push_path(&a); if let Some(s) = a.stroke(&st, 0.05) { b.push_path(&s) } b.finish() }) } else { o }.map(Arc::new);
        self.glyphs.lock().unwrap().insert((g, fat), o.clone()); o }
}
/// Loads the bundled fonts once for the whole program.
pub fn fonts(assets: &Path) -> &'static Fonts { FONTS_.get_or_init(|| {
    let mut list = vec![]; let mut names: Vec<(String, u16)> = vec![]; let mut v: Vec<PathBuf> = std::fs::read_dir(assets.join("fonts")).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default(); v.sort();
    for p in v { let n = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(); let Some((a, w)) = n.rsplit_once('-') else { continue }; if let Some(f) = std::fs::read(&p).ok().and_then(|d| Font::new(d, 0)) { list.push(f); names.push((a.into(), w.parse().unwrap_or(400))) } }
    let fam = FONTS.iter().map(|f| { let k = f.0.trim_start_matches("PX ").replace(' ', "").to_lowercase(); names.iter().enumerate().filter(|x| x.1 .0 == k).map(|x| (x.1 .1, x.0)).collect() }).collect(); Fonts { list, fam, sys: Mutex::new(HashMap::new()) } }) }
impl Fonts {
    /// The font of a family and whether it must be thickened to look bold.
    fn pick(&'static self, i: u8, bold: bool) -> Option<(&'static Font, bool)> { let f = self.fam.get(i as usize).filter(|f| !f.is_empty()).or(self.fam.first())?; let want = if bold { 700 } else { 400 }; let b = f.iter().min_by_key(|x| (x.0 as i32 - want).abs())?; Some((&self.list[b.1], bold && b.0 < 600)) }
    /// A font for a character that the chosen one lacks: bundled first, then the fonts of the system.
    fn other(&'static self, c: char) -> Option<&'static Font> {
        if let Some(f) = self.fam.first().and_then(|f| f.iter().find(|x| x.0 == 400)).map(|x| &self.list[x.1]).filter(|f| f.has(c)).or_else(|| self.list.iter().find(|f| f.has(c))) { return Some(f); }
        let mut m = self.sys.lock().unwrap(); if let Some(f) = m.get(&c) { return *f; } let mut files = vec![]; let home = std::env::var("HOME").unwrap_or_default();
        let dirs = if cfg!(target_os = "android") { vec!["/system/fonts".to_string()] } else if cfg!(target_os = "macos") { vec!["/System/Library/Fonts".into(), "/Library/Fonts".into(), format!("{home}/Library/Fonts")] } else { vec!["/usr/share/fonts".into(), "/usr/local/share/fonts".into(), format!("{home}/.local/share/fonts")] };
        fn walk(d: &Path, o: &mut Vec<PathBuf>, n: u32) { if n > 5 { return; } for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { walk(&p, o, n + 1) } else if p.extension().is_some_and(|x| ["ttf", "otf", "ttc"].iter().any(|y| x.eq_ignore_ascii_case(y))) { o.push(p) } } } for d in dirs { walk(Path::new(&d), &mut files, 0) }
        files.sort_by_key(|p| { let n = p.to_string_lossy().to_lowercase(); (!(n.contains("sans") || n.contains("arial")), n.contains("bold") || n.contains("italic") || n.contains("mono"), n.len()) });
        let known = m.values().flatten().find(|f| f.has(c)).copied(); let f = known.or_else(|| files.iter().filter(|p| std::fs::metadata(p).is_ok_and(|m| m.len() < 40_000_000)).find_map(|p| { let d = std::fs::read(p).ok()?; let f = rustybuzz::ttf_parser::Face::parse(&d, 0).ok()?; let g = f.glyph_index(c)?; f.glyph_bounding_box(g)?; Font::new(d, 0) }).map(|f| &*Box::leak(Box::new(f)))); m.insert(c, f); f }
}

struct Gl { f: &'static Font, g: u16, x: f32, y: f32 }
/// A character cell: UTF-16 range, horizontal span and direction.
struct Ch { a: usize, b: usize, x: f32, w: f32, rtl: bool }
struct Line { y: f32, h: f32, a: usize, b: usize, edge: f32, cells: Vec<Ch> }
pub struct Layout { gl: Vec<Gl>, lines: Vec<Line>, size: f32, fat: bool, pub w: f32, pub h: f32, tw: f32, th: f32, pub tex: RefCell<Option<(f32, crate::gfx::Bmp, f32, f32)>>, pub key: Key }
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Key { pub s: String, pub font: u8, pub size: u32, pub bold: bool, pub al: u8, pub wrap: bool, pub w: u32, pub h: u32, pub near: bool, pub trim: bool }

/// Part of a paragraph with one direction and one font.
struct Seg { a: usize, b: usize, rtl: bool, f: &'static Font }
/// Shapes a segment. Returns glyphs in visual order: (glyph, byte offset, advance, dx, dy), in em units.
fn shape(s: &str, g: &Seg) -> Vec<(u16, usize, f32, f32, f32)> {
    let mut b = rustybuzz::UnicodeBuffer::new(); b.push_str(&s[g.a..g.b]); b.guess_segment_properties(); b.set_direction(if g.rtl { rustybuzz::Direction::RightToLeft } else { rustybuzz::Direction::LeftToRight }); let o = rustybuzz::shape(&g.f.face, &[], b); let u = g.f.face.units_per_em() as f32;
    o.glyph_infos().iter().zip(o.glyph_positions()).map(|(i, p)| { let z = s[g.a + i.cluster as usize..].chars().next().is_some_and(|c| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2066}'..='\u{2069}' | '\u{feff}')); (i.glyph_id as u16, g.a + i.cluster as usize, if z { 0. } else { p.x_advance as f32 / u }, p.x_offset as f32 / u, -p.y_offset as f32 / u) }).collect() }
impl Layout {
    pub fn new(fs: &'static Fonts, key: Key) -> Option<Layout> {
        let size = f32::from_bits(key.size); let (w, h) = (f32::from_bits(key.w), f32::from_bits(key.h)); let (main, fat) = fs.pick(key.font, key.bold)?; let l = Self::build(fs, main, fat, &key.s, &key, size, w, h);
        if !key.trim || key.wrap || l.tw <= w + 0.01 { return Some(l); }
        let cs: Vec<(usize, char)> = key.s.char_indices().collect(); let (mut lo, mut hi) = (0, cs.len()); let cut = |n: usize| format!("{}…", key.s[..cs.get(n).map(|c| c.0).unwrap_or(key.s.len())].trim_end()); while lo + 1 < hi { let m = (lo + hi) / 2; if Self::build(fs, main, fat, &cut(m), &key, size, w, h).tw <= w { lo = m } else { hi = m } } Some(Self::build(fs, main, fat, &cut(lo), &key, size, w, h)) }
    #[allow(clippy::too_many_arguments)]
    fn build(fs: &'static Fonts, main: &'static Font, fat: bool, s: &str, key: &Key, size: f32, w: f32, h: f32) -> Layout {
        let mut o = Layout { gl: vec![], lines: vec![], size, fat, w, h, tw: 0., th: 0., tex: RefCell::new(None), key: key.clone() }; let mut u16base = 0; let mut y = 0.;
        for para in s.split('\n') {
            let mut u = vec![0usize; para.len() + 1]; { let mut n = u16base; for (i, c) in para.char_indices() { for k in 0..c.len_utf8() { u[i + k] = n } n += c.len_utf16() } u[para.len()] = n }
            let bidi = BidiInfo::new(para, Some(Level::rtl())); let mut font: Vec<&'static Font> = Vec::with_capacity(para.len()); let mut cur = main;
            for c in para.chars() { let keep = c.is_whitespace() || c.is_control() || matches!(c, '\u{300}'..='\u{36f}' | '\u{591}'..='\u{5bd}' | '\u{5bf}' | '\u{5c1}'..='\u{5c7}' | '\u{200b}'..='\u{200f}' | '\u{fe0f}'); if !keep { cur = if main.has(c) { main } else { fs.other(c).unwrap_or(main) } } else if c.is_whitespace() { cur = main } for _ in 0..c.len_utf8() { font.push(cur) } }
            let segs = |a: usize, b: usize, rtl: bool| { let mut v: Vec<Seg> = vec![]; for (i, _) in para[a..b].char_indices() { let i = a + i; if v.last().is_none_or(|s| !std::ptr::eq(s.f, font[i])) { if let Some(l) = v.last_mut() { l.b = i } v.push(Seg { a: i, b, rtl, f: font[i] }) } } if rtl { v.reverse() } v };
            // width of every character, for breaking lines
            let mut adv = vec![0f32; para.len() + 1]; if key.wrap { let mut a = 0; while a < para.len() { let l = bidi.levels[a]; let mut b = a; while b < para.len() && bidi.levels[b] == l { b += 1 } for g in segs(a, b, l.is_rtl()) { for (_, c, d, _, _) in shape(para, &g) { adv[c] += d * size } } a = b } }
            let mut cuts = vec![]; if key.wrap && !para.is_empty() { let (mut st, mut last, mut x) = (0usize, 0usize, 0f32); let ops: Vec<usize> = unicode_linebreak::linebreaks(para).map(|b| b.0).collect(); let mut pos = 0;
                for e in ops { let word: f32 = adv[pos..e].iter().sum(); let vis: f32 = adv[pos..pos + para[pos..e].trim_end().len()].iter().sum(); if x + vis > w + 0.01 && last > st { cuts.push((st, last)); st = last; x = 0. }
                    if vis > w + 0.01 { for (i, c) in para[pos..e].char_indices() { let i = pos + i; if x + adv[i] > w && i > st && !c.is_whitespace() { cuts.push((st, i)); st = i; x = 0. } x += adv[i] } } else { x += word } last = e; pos = e } if st < para.len() { cuts.push((st, para.len())) } } else { cuts.push((0, para.len())) }
            for (a, b) in cuts {
                let mut runs: Vec<Seg> = vec![]; if a < b { let pi = &bidi.paragraphs[0]; let (lv, rs) = bidi.visual_runs(pi, a..b); for q in rs { let rtl = lv[q.start].is_rtl(); runs.extend(segs(q.start, q.end, rtl)) } }
                let end = a + para[a..b].trim_end().len(); let (mut asc, mut desc, mut gap) = (main.asc, main.desc, main.gap); let mut gl = vec![]; let mut cells: Vec<Ch> = vec![]; let (mut x, mut hang) = (0f32, 0f32);
                for g in &runs { asc = asc.max(g.f.asc); desc = desc.max(g.f.desc); gap = gap.max(g.f.gap); let v = shape(para, g); let mut starts: Vec<usize> = v.iter().map(|q| q.1).collect(); starts.sort(); starts.dedup();
                    for (id, c, d, dx, dy) in v { let e = starts.get(starts.partition_point(|z| *z <= c)).copied().unwrap_or(g.b); let d = d * size; if c >= end { hang += d } gl.push(Gl { f: g.f, g: id, x: x + dx * size, y: dy * size }); match cells.last_mut().filter(|q| q.a == u[c]) { Some(q) => q.w += d, None => cells.push(Ch { a: u[c], b: u[e], x, w: d, rtl: g.rtl }) } x += d } }
                let tw = x - if key.trim || key.wrap { hang } else { 0. }; let hang = x - tw; let left = match key.al { 0 => w - tw, 1 => (w - tw) / 2., _ => 0. }; let lh = (asc + desc + gap) * size; let base = y + asc * size + gap * size / 2.;
                for q in &mut gl { q.x += left - hang; q.y += base } for q in &mut cells { q.x += left - hang } o.gl.append(&mut gl); o.tw = o.tw.max(tw); o.lines.push(Line { y, h: lh, a: u[a], b: u[b], edge: left + tw, cells }); y += lh }
            u16base = u[para.len()] + 1; }
        o.th = y; if !key.near { let d = (h - y) / 2.; for g in &mut o.gl { g.y += d } for l in &mut o.lines { l.y += d } } o
    }
    /// Calls `f` with every glyph shape and its transform.
    pub fn each(&self, mut f: impl FnMut(&tiny_skia::Path, tiny_skia::Transform)) { for g in &self.gl { if let Some(p) = g.f.outline(g.g, self.fat) { let k = self.size / g.f.face.units_per_em() as f32; f(&p, tiny_skia::Transform::from_row(k, 0., 0., k, g.x, g.y)) } } }
    /// Box around everything that is drawn.
    pub fn ink(&self) -> Option<R> { let (mut a, mut b, mut c, mut d) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN); self.each(|p, t| { let q = p.bounds(); let k = t.sx; a = a.min(q.left() * k + t.tx); b = b.min(q.top() * k + t.ty); c = c.max(q.right() * k + t.tx); d = d.max(q.bottom() * k + t.ty) }); if c > a && d > b { Some(r(a, b, c - a, d - b)) } else { None } }
}
pub type Lay = std::rc::Rc<Layout>;
pub fn lay_size(l: &Lay) -> (f32, f32) { (l.tw, l.th) }
/// Prepares a layout for editing: nothing is trimmed, and several lines start at the top.
pub fn lay_edit(l: Lay, multi: bool) -> Lay { let k = Key { near: multi, trim: false, ..l.key.clone() }; FONTS_.get().and_then(|f| Layout::new(f, k)).map(std::rc::Rc::new).unwrap_or(l) }
/// Caret position before UTF-16 unit `c`, or after it when `after` is set: (x, y, line height).
pub fn lay_caret(l: &Lay, c: usize, after: bool) -> (f32, f32, f32) {
    for n in &l.lines { if let Some(q) = n.cells.iter().find(|q| c >= q.a && c < q.b) { return (if q.rtl == after { q.x } else { q.x + q.w }, n.y, n.h); } }
    let n = l.lines.iter().rev().find(|n| c >= n.a).or(l.lines.first()); match n { Some(n) => (if n.cells.is_empty() { n.edge } else { n.cells.iter().find(|q| q.b == n.b).map(|q| if q.rtl { q.x } else { q.x + q.w }).unwrap_or(n.edge) }, n.y, n.h), None => (l.w, 0., l.size * 1.3) } }
pub fn lay_hit(l: &Lay, x: f32, y: f32) -> usize { let Some(n) = l.lines.iter().find(|n| y < n.y + n.h).or(l.lines.last()) else { return 0 }; let d = |q: &Ch| (q.x - x).max(x - q.x - q.w).max(0.); match n.cells.iter().min_by(|a, b| d(a).total_cmp(&d(b))) { Some(q) => if (x > q.x + q.w / 2.) == q.rtl { q.a } else { q.b }, None => n.a } }
pub fn lay_rects(l: &Lay, a: usize, b: usize) -> Vec<R> { let mut v: Vec<R> = vec![]; for n in &l.lines { for q in n.cells.iter().filter(|q| q.a < b && q.b > a) { match v.last_mut() { Some(p) if p.y == n.y && (p.right() - q.x).abs() < 0.05 => p.w += q.w, _ => v.push(r(q.x, n.y, q.w, n.h)) } } } v }
