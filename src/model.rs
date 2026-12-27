//! Project data model and its on-disk representation.
use crate::face::Face;
use crate::img::{similar, Quality};
use crate::json::J;
use crate::{arr, obj};

#[derive(Clone, Default)]
pub struct Photo {
    pub path: String, pub w: u32, pub h: u32, pub orient: u8, pub time: i64, pub mtime: i64, pub size: u64,
    pub done: bool, pub bad: bool, pub gone: bool, pub q: Quality, pub faces: Vec<Face>,
    pub score: f32, pub group: u32, pub best: bool, /// 0 automatic, 1 chosen by the user, -1 rejected by the user
    pub user: i8, pub sel: bool,
}
impl Photo {
    pub fn aspect(&self) -> f32 { if self.h == 0 { 1.5 } else { (self.w as f32 / self.h as f32).clamp(0.2, 5.0) } }
    pub fn name(&self) -> &str { self.path.rsplit(['\\', '/']).next().unwrap_or("") }
    fn big(&self) -> impl Iterator<Item = &Face> { let m = self.faces.iter().map(|f| f.r[2]).fold(0.0, f32::max); self.faces.iter().filter(move |f| f.r[2] > m * 0.4) }
    pub fn face_sharp(&self) -> f32 { let (mut s, mut n) = (0.0, 0.0); for f in self.big() { s += f.sharp; n += 1.0 } if n == 0.0 { -1.0 } else { s / n } }
    pub fn blurry(&self) -> bool { self.done && if self.faces.is_empty() { self.q.sharp < 0.22 } else { self.face_sharp() < 0.30 && self.q.sharp < 0.34 } }
    pub fn closed_eyes(&self) -> bool { self.big().any(|f| f.eyes >= 0.0 && f.eyes < 0.35 && f.sharp > 0.2 && f.look > 0.25) }
    pub fn looking(&self) -> bool { !self.faces.is_empty() && self.big().all(|f| f.look > 0.5 && !(0.0..0.35).contains(&f.eyes)) }
    pub fn smiling(&self) -> bool { let n = self.big().count(); n > 0 && self.big().filter(|f| f.smile > 0.5).count() * 2 >= n }
    pub fn dark(&self) -> bool { self.done && self.q.expo < 0.45 }
    pub fn compute_score(&mut self) {
        if !self.done { self.score = 0.0; return; }
        let fs = self.face_sharp();
        let sharp = if fs >= 0.0 { fs.max(self.q.sharp) * 0.6 + fs * 0.4 } else { self.q.sharp };
        let mut s = (sharp / 0.6).min(1.0) * 38.0 + self.q.expo * 20.0 + self.q.contrast * 8.0 + self.q.color * 6.0;
        if fs >= 0.0 {
            let (mut e, mut l, mut m, mut n) = (0.0, 0.0, 0.0, 0.0f32);
            for f in self.big() { e += if f.eyes < 0.0 { 0.7 } else { f.eyes }; l += f.look; m += if f.expr == 3 { f.smile } else if f.expr == 4 { 0.55 } else { 0.2 }; n += 1.0 }
            s += (e * 11.0 + l * 8.0 + m * 9.0) / n;
        } else { s += 15.0 }
        if self.blurry() { s *= 0.55 }
        if self.w.min(self.h) < 700 { s *= 0.85 }
        self.score = s.clamp(0.0, 100.0);
    }
    /// Union of the faces, normalized; None when there are none.
    pub fn face_box(&self) -> Option<[f32; 4]> {
        let mut b = [1.0f32, 1.0, 0.0, 0.0]; let mut n = 0;
        for f in self.big() { b[0] = b[0].min(f.r[0]); b[1] = b[1].min(f.r[1] - f.r[3] * 0.25); b[2] = b[2].max(f.r[0] + f.r[2]); b[3] = b[3].max(f.r[1] + f.r[3]); n += 1 }
        if n == 0 { None } else { Some([b[0].clamp(0.0, 1.0), b[1].clamp(0.0, 1.0), b[2].clamp(0.0, 1.0), b[3].clamp(0.0, 1.0)]) }
    }
}
pub const ROLES: [&str; 5] = ["לא הוגדר", "ילד", "הורה", "סב", "אורח"];
#[derive(Clone, Default)]
pub struct Person { pub id: u32, pub name: String, pub family: String, pub role: u8, pub hidden: bool, pub cover: (usize, usize) }

#[derive(Clone, Debug, PartialEq)]
pub struct Bg { pub kind: u8, pub c: [u32; 3], pub seed: u32, pub photo: i32 }
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Photo { ph: i32, shape: u8, frame: u8, fcol: u32, zoom: f32, px: f32, py: f32, filter: u8, flip: bool },
    Text { s: String, font: u8, size: f32, col: u32, align: u8, bold: bool, back: u32 },
    Sticker { asset: String, tint: u32, flip: bool },
    Rect { col: u32, shape: u8, line: f32 },
}
#[derive(Clone, Debug, PartialEq)]
pub struct Item { pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub rot: f32, pub op: f32, pub shadow: bool, pub k: Kind }
#[derive(Clone, Debug, PartialEq)]
pub struct Page { pub bg: Bg, pub items: Vec<Item>, pub layout: u32, pub theme: u16, pub tag: String, pub rev: u32 }
#[derive(Clone, Debug, PartialEq)]
pub struct Album { pub title: String, pub w: f32, pub h: f32, pub theme: u16, pub pages: Vec<Page> }

static REV: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
pub fn new_rev() -> u32 { REV.fetch_add(1, std::sync::atomic::Ordering::Relaxed) }
impl Page {
    pub fn touch(&mut self) { self.rev = new_rev() }
    pub fn photos(&self) -> Vec<i32> { self.items.iter().filter_map(|i| if let Kind::Photo { ph, .. } = &i.k { Some(*ph) } else { None }).collect() }
}
#[derive(Clone, Default)]
pub struct Project {
    pub id: String, pub name: String, pub folders: Vec<String>, pub photos: Vec<Photo>, pub people: Vec<Person>, pub next_person: u32,
    pub album: Option<Album>, pub prompt: String, pub modified: i64, pub strict: f32,
}
pub fn col(c: u32) -> J { J::Str(format!("{c:08x}")) }
pub fn uncol(j: &J) -> u32 { u32::from_str_radix(j.s().trim_start_matches('#'), 16).map(|v| if j.s().len() < 8 { v | 0xff000000 } else { v }).unwrap_or(0xff000000) }
fn r3(v: f32) -> f32 { (v * 1000.0).round() / 1000.0 }

impl Item {
    pub fn json(&self) -> J {
        let k = match &self.k {
            Kind::Photo { ph, shape, frame, fcol, zoom, px, py, filter, flip } => obj! {"t"=>"p","ph"=>*ph,"sh"=>*shape,"fr"=>*frame,"fc"=>col(*fcol),"z"=>r3(*zoom),"px"=>r3(*px),"py"=>r3(*py),"fi"=>*filter,"fl"=>*flip},
            Kind::Text { s, font, size, col: c, align, bold, back } => obj! {"t"=>"t","s"=>s,"f"=>*font,"sz"=>r3(*size),"c"=>col(*c),"a"=>*align,"b"=>*bold,"bk"=>col(*back)},
            Kind::Sticker { asset, tint, flip } => obj! {"t"=>"s","a"=>asset,"c"=>col(*tint),"fl"=>*flip},
            Kind::Rect { col: c, shape, line } => obj! {"t"=>"r","c"=>col(*c),"sh"=>*shape,"l"=>r3(*line)},
        };
        obj! {"r"=>arr![r3(self.x), r3(self.y), r3(self.w), r3(self.h), r3(self.rot), r3(self.op)],"sd"=>self.shadow,"k"=>k}
    }
    pub fn from(j: &J) -> Option<Item> {
        let r = j.get("r"); let k = j.get("k");
        let kind = match k.get("t").s() {
            "p" => Kind::Photo { ph: k.get("ph").i(-1) as i32, shape: k.get("sh").i(0) as u8, frame: k.get("fr").i(0) as u8, fcol: uncol(k.get("fc")), zoom: k.get("z").f(1.0).clamp(1.0, 8.0), px: k.get("px").f(0.5), py: k.get("py").f(0.5), filter: k.get("fi").i(0) as u8, flip: k.get("fl").b(false) },
            "t" => Kind::Text { s: k.get("s").string(), font: k.get("f").i(0) as u8, size: k.get("sz").f(8.0), col: uncol(k.get("c")), align: k.get("a").i(1) as u8, bold: k.get("b").b(false), back: uncol(k.get("bk")) },
            "s" => Kind::Sticker { asset: k.get("a").string(), tint: uncol(k.get("c")), flip: k.get("fl").b(false) },
            "r" => Kind::Rect { col: uncol(k.get("c")), shape: k.get("sh").i(0) as u8, line: k.get("l").f(0.0) },
            _ => return None,
        };
        Some(Item { x: r.at(0).f(0.0), y: r.at(1).f(0.0), w: r.at(2).f(10.0).max(1.0), h: r.at(3).f(10.0).max(1.0), rot: r.at(4).f(0.0), op: r.at(5).f(1.0), shadow: j.get("sd").b(false), k: kind })
    }
}
impl Page {
    pub fn json(&self) -> J {
        obj! {"bg"=>obj!{"k"=>self.bg.kind,"c"=>J::Arr(self.bg.c.iter().map(|c| col(*c)).collect()),"s"=>self.bg.seed,"p"=>self.bg.photo},"l"=>self.layout,"th"=>self.theme as u32,"tag"=>&self.tag,"i"=>J::Arr(self.items.iter().map(|i| i.json()).collect())}
    }
    pub fn from(j: &J) -> Page {
        let b = j.get("bg"); let c = b.get("c");
        Page { bg: Bg { kind: b.get("k").i(0) as u8, c: [uncol(c.at(0)), uncol(c.at(1)), uncol(c.at(2))], seed: b.get("s").i(0) as u32, photo: b.get("p").i(-1) as i32 }, layout: j.get("l").i(0) as u32, theme: j.get("th").i(0) as u16, tag: j.get("tag").string(), items: j.get("i").arr().iter().filter_map(Item::from).collect(), rev: new_rev() }
    }
}
impl Project {
    /// Everything except the heavy per-photo analysis.
    pub fn main_json(&self) -> J {
        obj! {"v"=>1,"id"=>&self.id,"name"=>&self.name,"folders"=>J::Arr(self.folders.iter().map(J::from).collect()),"next"=>self.next_person,"prompt"=>&self.prompt,"modified"=>self.modified,"strict"=>self.strict,"count"=>self.photos.iter().filter(|p| !p.gone).count(),
            "people"=>J::Arr(self.people.iter().map(|p| obj!{"id"=>p.id,"name"=>&p.name,"family"=>&p.family,"role"=>p.role,"hidden"=>p.hidden,"cover"=>arr![p.cover.0, p.cover.1]}).collect()),
            "album"=>match &self.album { None => J::Null, Some(a) => obj!{"title"=>&a.title,"w"=>a.w,"h"=>a.h,"theme"=>a.theme as u32,"pages"=>J::Arr(a.pages.iter().map(|p| p.json()).collect())} }}
    }
    pub fn photos_json(&self) -> J {
        J::Arr(self.photos.iter().map(|p| {
            let faces = p.faces.iter().map(|f| {
                let mut n: Vec<J> = f.r.iter().map(|v| J::from((*v * 1e4).round() / 1e4)).collect();
                for l in f.lm { n.push(J::from((l[0] * 1e4).round() / 1e4)); n.push(J::from((l[1] * 1e4).round() / 1e4)) }
                for v in [f.score, f.eyes, f.smile, f.look, f.sharp] { n.push(J::from(r3(v))) }
                obj! {"n"=>J::Arr(n),"x"=>f.expr,"p"=>f.person,"e"=>hex(&f.emb.iter().map(|v| *v as u8).collect::<Vec<_>>())}
            }).collect::<Vec<_>>();
            obj! {"p"=>&p.path,"n"=>arr![p.w, p.h, p.orient, p.time, p.mtime, p.size as f64],"f"=>arr![p.done, p.bad, p.gone, p.sel],"u"=>p.user as i32,
                "q"=>arr![p.q.sharp, p.q.expo, p.q.contrast, p.q.color],"hs"=>format!("{:016x}{:016x}", p.q.hash[0], p.q.hash[1]),"t"=>hex(&p.q.tone),"fc"=>faces}
        }).collect())
    }
    pub fn from_json(m: &J, ph: &J) -> Project {
        let mut pr = Project { id: m.get("id").string(), name: m.get("name").string(), folders: m.get("folders").arr().iter().map(|x| x.string()).collect(), next_person: m.get("next").i(1) as u32, prompt: m.get("prompt").string(), modified: m.get("modified").i(0), strict: m.get("strict").f(0.5), ..Default::default() };
        for p in m.get("people").arr() { pr.people.push(Person { id: p.get("id").i(0) as u32, name: p.get("name").string(), family: p.get("family").string(), role: (p.get("role").i(0) as u8).min(4), hidden: p.get("hidden").b(false), cover: (p.get("cover").at(0).i(0) as usize, p.get("cover").at(1).i(0) as usize) }) }
        for p in ph.arr() {
            let (n, f, q) = (p.get("n"), p.get("f"), p.get("q")); let hs = p.get("hs").s();
            let mut o = Photo { path: p.get("p").string(), w: n.at(0).i(0) as u32, h: n.at(1).i(0) as u32, orient: n.at(2).i(1) as u8, time: n.at(3).i(0), mtime: n.at(4).i(0), size: n.at(5).i(0) as u64, done: f.at(0).b(false), bad: f.at(1).b(false), gone: f.at(2).b(false), sel: f.at(3).b(false), user: p.get("u").i(0) as i8, ..Default::default() };
            o.q = Quality { sharp: q.at(0).f(0.0), expo: q.at(1).f(0.0), contrast: q.at(2).f(0.0), color: q.at(3).f(0.0), hash: [hs.get(..16).and_then(|s| u64::from_str_radix(s, 16).ok()).unwrap_or(0), hs.get(16..32).and_then(|s| u64::from_str_radix(s, 16).ok()).unwrap_or(0)], tone: unhex(p.get("t").s()) };
            for f in p.get("fc").arr() {
                let n = f.get("n"); let mut g = Face { expr: f.get("x").i(4).clamp(0, 6) as u8, person: f.get("p").i(0) as u32, emb: unhex(f.get("e").s()).iter().map(|b| *b as i8).collect(), ..Default::default() };
                for i in 0..4 { g.r[i] = n.at(i).f(0.0) } for i in 0..5 { g.lm[i] = [n.at(4 + i * 2).f(0.0), n.at(5 + i * 2).f(0.0)] }
                g.score = n.at(14).f(0.0); g.eyes = n.at(15).f(0.0); g.smile = n.at(16).f(0.0); g.look = n.at(17).f(0.0); g.sharp = n.at(18).f(0.0); o.faces.push(g);
            }
            o.compute_score(); pr.photos.push(o);
        }
        // keep references valid even if a file was edited by hand
        let n = pr.photos.len();
        for p in &mut pr.people { let ok = pr.photos.get(p.cover.0).is_some_and(|x| p.cover.1 < x.faces.len()); if !ok { p.cover = (usize::MAX, 0) } }
        let a = m.get("album");
        if a.get("w").num().is_some() {
            let mut al = Album { title: a.get("title").string(), w: a.get("w").f(300.0).clamp(50.0, 1000.0), h: a.get("h").f(300.0).clamp(50.0, 1000.0), theme: a.get("theme").i(0) as u16, pages: a.get("pages").arr().iter().map(Page::from).collect() };
            for p in &mut al.pages { if p.bg.photo >= n as i32 { p.bg.photo = -1 } for i in &mut p.items { if let Kind::Photo { ph, .. } = &mut i.k { if *ph >= n as i32 { *ph = -1 } } } }
            pr.album = Some(al);
        }
        pr.regroup(); pr
    }
    /// Marks groups of near-identical photos and the best one of each.
    pub fn regroup(&mut self) {
        let mut ord: Vec<usize> = (0..self.photos.len()).filter(|i| self.photos[*i].done && !self.photos[*i].gone && !self.photos[*i].bad).collect();
        ord.sort_by_key(|i| self.photos[*i].time);
        for p in &mut self.photos { p.group = 0; p.best = true }
        let mut par: Vec<usize> = (0..ord.len()).collect();
        fn root(p: &mut [usize], mut i: usize) -> usize { while p[i] != i { p[i] = p[p[i]]; i = p[i] } i }
        for a in 0..ord.len() { for b in a + 1..ord.len() {
            let (x, y) = (&self.photos[ord[a]], &self.photos[ord[b]]);
            let dt = if x.time == 0 || y.time == 0 { 1 << 40 } else { y.time - x.time };
            if similar(&x.q, &y.q, dt) && (x.aspect() - y.aspect()).abs() < 0.25 { let (p, q) = (root(&mut par, a), root(&mut par, b)); par[q] = p }
        } }
        let mut m: std::collections::HashMap<usize, Vec<usize>> = Default::default();
        for i in 0..ord.len() { let r = root(&mut par, i); m.entry(r).or_default().push(ord[i]) }
        let mut keys: Vec<_> = m.into_iter().filter(|(_, v)| v.len() > 1).collect(); keys.sort();
        for (g, (_, v)) in keys.into_iter().enumerate() {
            let b = *v.iter().max_by(|a, b| { let k = |i: usize| (self.photos[i].user > 0, self.photos[i].score + (self.photos[i].w as f32 * self.photos[i].h as f32).log2()); let (x, y) = (k(**a), k(**b)); x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)) }).unwrap();
            for i in v { self.photos[i].group = g as u32 + 1; self.photos[i].best = i == b }
        }
    }
    /// Automatic selection. `strict` 0..1 moves the quality threshold.
    pub fn autoselect(&mut self) {
        let mut sc: Vec<f32> = self.photos.iter().filter(|p| p.done && !p.gone && p.best && !p.blurry()).map(|p| p.score).collect();
        sc.sort_by(|a, b| a.total_cmp(b));
        let cut = if sc.is_empty() { 0.0 } else { sc[((sc.len() as f32 * self.strict * 0.85) as usize).min(sc.len() - 1)].min(82.0) };
        for p in &mut self.photos {
            p.sel = !p.gone && !p.bad && match p.user { 1 => true, -1 => false, _ => p.done && p.best && !p.blurry() && !(p.closed_eyes() && self.strict > 0.15) && p.score >= cut };
        }
    }
    pub fn person(&self, id: u32) -> Option<&Person> { self.people.iter().find(|p| p.id == id) }
    pub fn label(&self, id: u32) -> String { match self.person(id) { Some(p) if !p.name.is_empty() => p.name.clone(), Some(p) => format!("אדם {}", p.id), None => String::new() } }
    pub fn in_photo(&self, i: usize) -> Vec<u32> { let mut v: Vec<u32> = self.photos[i].faces.iter().map(|f| f.person).filter(|p| *p > 0).collect(); v.sort(); v.dedup(); v }
    pub fn person_photos(&self, id: u32) -> Vec<usize> { (0..self.photos.len()).filter(|i| !self.photos[*i].gone && self.photos[*i].faces.iter().any(|f| f.person == id)).collect() }
    pub fn families(&self) -> Vec<String> { let mut v: Vec<String> = vec![]; for p in &self.people { if !p.hidden && !p.family.is_empty() && !v.contains(&p.family) { v.push(p.family.clone()) } } v }
    /// (Re)builds people from the detected faces while keeping everyone the user already named or edited.
    pub fn cluster_people(&mut self) {
        let mut ids = vec![]; let mut w = vec![];
        for (i, p) in self.photos.iter().enumerate() { if p.gone { continue; } for (k, f) in p.faces.iter().enumerate() {
            let px = f.r[2] * p.w as f32; if f.emb.len() != 128 || px < 40.0 || f.sharp < 0.08 || f.score < 0.78 { continue; }
            ids.push((i, k)); w.push(f.score * (0.3 + f.sharp) * (0.35 + f.look) * (px / 200.0).min(1.0).sqrt());
        } }
        let known: Vec<Person> = self.people.iter().filter(|p| !p.name.is_empty() || !p.family.is_empty() || p.role > 0 || p.hidden).cloned().collect();
        let seeds: Vec<Vec<Vec<i8>>> = known.iter().map(|k| ids.iter().filter(|(i, f)| self.photos[*i].faces[*f].person == k.id).map(|(i, f)| self.photos[*i].faces[*f].emb.clone()).collect()).collect();
        let e: Vec<&[i8]> = ids.iter().map(|(i, f)| &self.photos[*i].faces[*f].emb[..]).collect();
        let (asg, n) = crate::face::cluster(&e, &w, &seeds);
        let mut cnt = vec![0; n]; for a in &asg { cnt[*a] += 1 }
        for p in &mut self.photos { for f in &mut p.faces { f.person = 0 } }
        let mut ord: Vec<usize> = (known.len()..n).filter(|k| cnt[*k] >= 2).collect(); ord.sort_by_key(|k| std::cmp::Reverse(cnt[*k]));
        let mut idm = vec![0u32; n]; for (k, p) in known.iter().enumerate() { idm[k] = p.id }
        self.people = known; self.next_person = self.next_person.max(self.people.iter().map(|p| p.id).max().unwrap_or(0) + 1);
        for k in ord { idm[k] = self.next_person; self.people.push(Person { id: self.next_person, ..Default::default() }); self.next_person += 1 }
        let mut best: std::collections::HashMap<u32, f32> = Default::default();
        for (j, (i, f)) in ids.iter().enumerate() {
            let id = idm[asg[j]]; if id == 0 { continue; } self.photos[*i].faces[*f].person = id;
            let b = best.entry(id).or_insert(-1.0); if w[j] > *b { *b = w[j]; if let Some(p) = self.people.iter_mut().find(|p| p.id == id) { p.cover = (*i, *f) } }
        }
        let cnt: std::collections::HashMap<u32, usize> = self.people.iter().map(|p| (p.id, self.person_photos(p.id).len())).collect();
        self.people.sort_by_key(|p| (p.name.is_empty(), std::cmp::Reverse(cnt[&p.id])));
    }
    pub fn merge_people(&mut self, keep: u32, other: u32) {
        if keep == other { return; }
        for p in &mut self.photos { for f in &mut p.faces { if f.person == other { f.person = keep } } }
        if let Some(i) = self.people.iter().position(|p| p.id == other) { let o = self.people.remove(i); if let Some(k) = self.people.iter_mut().find(|p| p.id == keep) { if k.name.is_empty() { k.name = o.name } if k.family.is_empty() { k.family = o.family } if k.role == 0 { k.role = o.role } } }
    }
    /// Splits the photos into events by large gaps in time.
    pub fn events(&self, ids: &[usize]) -> Vec<Vec<usize>> {
        let mut v = ids.to_vec(); v.sort_by_key(|i| self.photos[*i].time);
        let mut o: Vec<Vec<usize>> = vec![];
        for i in v { let t = self.photos[i].time; match o.last_mut() { Some(l) if t - self.photos[*l.last().unwrap()].time < 20 * 3600 => l.push(i), _ => o.push(vec![i]) } }
        o
    }
}
fn hex(b: &[u8]) -> String { let h = b"0123456789abcdef"; let mut s = String::with_capacity(b.len() * 2); for x in b { s.push(h[(x >> 4) as usize] as char); s.push(h[(x & 15) as usize] as char) } s }
fn unhex(s: &str) -> Vec<u8> { let d = |c: u8| (c as char).to_digit(16).unwrap_or(0) as u8; s.as_bytes().chunks_exact(2).map(|c| d(c[0]) << 4 | d(c[1])).collect() }
