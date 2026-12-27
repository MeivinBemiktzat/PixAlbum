//! Understanding free-text instructions: the Gemini plan format and an offline Hebrew parser.
use crate::album::*;
use crate::img::{days, iso};
use crate::json::J;
use crate::model::*;
use crate::themes::*;
use crate::{arr, obj};

fn date(j: &J, end: bool) -> Option<i64> { let s = j.s(); let v: Vec<i64> = s.split(['-', '/']).filter_map(|x| x.trim().parse().ok()).collect(); if v.len() < 3 || !(1..=12).contains(&v[1]) || !(1..=31).contains(&v[2]) { return None; } Some((days(v[0], v[1], v[2]) + end as i64) * 86400) }
fn norm(s: &str) -> String { s.chars().filter(|c| !matches!(*c, '\u{591}'..='\u{5c7}' | '"' | '\'' | '׳' | '״' | '`')).collect::<String>().trim().to_string() }
pub fn find_person(p: &Project, n: &str) -> Option<u32> { let n = norm(n); if n.is_empty() { return None; } p.people.iter().find(|q| !q.name.is_empty() && norm(&q.name) == n).or_else(|| p.people.iter().find(|q| !q.name.is_empty() && (norm(&q.name).split(' ').next() == Some(&n) || p.label(q.id) == n))).map(|q| q.id) }

/// Text-only description of the project for the model. No image data and no file paths are included.
pub fn context(p: &Project) -> String {
    let sel: Vec<usize> = (0..p.photos.len()).filter(|i| p.photos[*i].sel && !p.photos[*i].gone).collect();
    let people: Vec<J> = p.people.iter().filter(|q| !q.hidden && !q.name.is_empty()).map(|q| obj! {"name"=>&q.name,"family"=>&q.family,"role"=>ROLES[q.role as usize],"photos"=>p.person_photos(q.id).iter().filter(|i| p.photos[**i].sel).count()}).collect();
    let mut pairs = vec![]; let nm: Vec<&Person> = p.people.iter().filter(|q| !q.hidden && !q.name.is_empty()).take(24).collect();
    for i in 0..nm.len() { for j in i + 1..nm.len() { let n = sel.iter().filter(|k| { let v = p.in_photo(**k); v.contains(&nm[i].id) && v.contains(&nm[j].id) }).count(); if n > 0 { pairs.push(arr![&nm[i].name, &nm[j].name, n]) } } }
    let ev: Vec<J> = p.events(&sel).iter().filter(|e| p.photos[e[0]].time > 0).take(60).map(|e| obj! {"from"=>iso(p.photos[e[0]].time),"to"=>iso(p.photos[*e.last().unwrap()].time),"photos"=>e.len()}).collect();
    obj! {"album_name"=>&p.name,"selected_photos"=>sel.len(),"group_photos"=>sel.iter().filter(|i| p.photos[**i].faces.len() >= 3).count(),"people"=>people,"together"=>pairs,"events"=>ev,"styles"=>J::Arr(THEMES.iter().map(|t| J::from(format!("{} ({})", t.name, GROUPS[t.group as usize]))).collect())}.dump()
}
pub fn system() -> &'static str {
"You plan printed Hebrew family photo albums for the PixAlbum desktop program. Turn the user's free-text instructions into an album plan as JSON. \
Rules: use only people names that appear in the project data, spelled exactly the same. Follow page counts literally: 'two pages for each child' means one section with pages=2 for every person whose role is ילד. \
Pages shared by several people use kind=together, match=all. Family pages use every member of that family with match=any. kind=cover comes first and kind=closing last unless the user objects. \
kind=opening is a family opening page. kind=group picks photos with three or more people. kind=event needs date_from/date_to (YYYY-MM-DD) taken from the events list. kind=mixed uses the remaining photos. \
photos_per_page is 1-12, or 0 for automatic. style must be one of the given style names (without the parentheses), or empty. Titles are short, warm, respectful Hebrew without emoji. \
Never use more photos than exist. Put anything you could not satisfy in notes, in Hebrew."
}
pub fn schema() -> J {
    let st = || obj! {"type"=>"STRING"}; let it = || obj! {"type"=>"INTEGER"};
    obj! {"type"=>"OBJECT","properties"=>obj!{"title"=>st(),"subtitle"=>st(),"style"=>st(),"photos_per_page"=>it(),"notes"=>obj!{"type"=>"ARRAY","items"=>st()},
        "sections"=>obj!{"type"=>"ARRAY","items"=>obj!{"type"=>"OBJECT","properties"=>obj!{"kind"=>obj!{"type"=>"STRING","enum"=>arr!["cover","opening","person","together","family","group","event","mixed","closing"]},"title"=>st(),"people"=>obj!{"type"=>"ARRAY","items"=>st()},"match"=>obj!{"type"=>"STRING","enum"=>arr!["any","all","only"]},"pages"=>it(),"photos_per_page"=>it(),"date_from"=>st(),"date_to"=>st(),"style"=>st()},"required"=>arr!["kind","title","pages"]}}},"required"=>arr!["title","sections"]}
}
pub fn from_json(p: &Project, j: &J) -> Option<Spec> {
    let mut s = Spec { title: j.get("title").string(), subtitle: j.get("subtitle").string(), theme: find_theme(j.get("style").s()), per: j.get("photos_per_page").i(0).clamp(0, 12) as usize, notes: j.get("notes").arr().iter().map(|x| x.string()).filter(|x| !x.is_empty()).collect(), sections: vec![] };
    for q in j.get("sections").arr().iter().take(150) {
        let mut ids = vec![]; for n in q.get("people").arr() { match find_person(p, n.s()) { Some(i) => if !ids.contains(&i) { ids.push(i) }, None => s.notes.push(format!("השם \"{}\" לא נמצא ברשימת האנשים", n.s())) } }
        let kind = match q.get("kind").s() { k @ ("cover" | "opening" | "person" | "together" | "family" | "group" | "event" | "mixed" | "closing") => k, _ => "mixed" };
        if matches!(kind, "person" | "together" | "family") && ids.is_empty() { continue; }
        s.sections.push(Section { kind: kind.into(), title: q.get("title").string(), mode: match q.get("match").s() { "all" => Match::All, "only" => Match::Only, _ => if kind == "together" { Match::All } else { Match::Any } }, people: ids, pages: if matches!(kind, "cover" | "closing") { 1 } else { q.get("pages").i(1).clamp(1, 60) as usize }, per: q.get("photos_per_page").i(0).clamp(0, 12) as usize, range: match (date(q.get("date_from"), false), date(q.get("date_to"), true)) { (Some(a), Some(b)) if b > a => Some((a, b)), _ => None }, theme: find_theme(q.get("style").s()), ids: None });
    }
    if s.sections.is_empty() { None } else { Some(s) }
}

const NUM: [(&str, usize); 24] = [("אחד", 1), ("אחת", 1), ("שני", 2), ("שתי", 2), ("שניים", 2), ("שתיים", 2), ("שלושה", 3), ("שלוש", 3), ("שלשה", 3), ("ארבעה", 4), ("ארבע", 4), ("חמישה", 5), ("חמש", 5), ("שישה", 6), ("שש", 6), ("שבעה", 7), ("שבע", 7), ("שמונה", 8), ("תשעה", 9), ("תשע", 9), ("עשרה", 10), ("עשר", 10), ("זוג", 2), ("כפול", 2)];
fn number(w: &str) -> Option<usize> { w.parse().ok().or_else(|| NUM.iter().find(|n| n.0 == w).map(|n| n.1)) }
/// "שני עמודים", "עמוד אחד", "3 עמודים", "עמוד"
fn pages_in(w: &[&str]) -> Option<usize> {
    for (i, x) in w.iter().enumerate() { let b = x.trim_start_matches(['ו', 'ב', 'ל', 'ה']); if b.starts_with("עמוד") || b.starts_with("דף") || b.starts_with("דפים") {
        if i > 0 { if let Some(n) = number(w[i - 1]) { return Some(n) } } if let Some(n) = w.get(i + 1).and_then(|x| number(x)) { if !w.get(i + 2).is_some_and(|y| y.starts_with("תמונ")) { return Some(n) } } return Some(1); }
        if b.starts_with("כפולה") || b.starts_with("כפולת") { return Some(2); } }
    None
}
fn per_in(w: &[&str]) -> Option<usize> { for i in 1..w.len() { if w[i].starts_with("תמונ") { if let Some(n) = number(w[i - 1]) { return Some(n.clamp(1, 12)) } } } None }
fn names_in(p: &Project, t: &str) -> Vec<u32> {
    let mut v: Vec<(usize, u32)> = vec![]; let t = format!(" {} ", t); let mut names: Vec<(String, u32)> = p.people.iter().filter(|q| !q.name.is_empty() && !q.hidden).map(|q| (norm(&q.name), q.id)).collect(); names.sort_by_key(|n| std::cmp::Reverse(n.0.chars().count())); let mut t2 = t.clone();
    for (n, id) in names { if n.is_empty() { continue; } let mut from = 0; while let Some(i) = t2[from..].find(&n) { let i = from + i; let e = i + n.len();
        let after = t2[e..].chars().next().is_none_or(|c| !c.is_alphanumeric()); let bw: String = t2[..i].chars().rev().take_while(|c| c.is_alphanumeric()).collect();
        // up to two prefix letters such as ל, ו, של, ול
        let ok = bw.chars().count() <= 2 && bw.chars().all(|c| "לובשהמכ".contains(c)); if after && ok { v.push((i, id)); t2 = t2.replacen(&n, &"·".repeat(n.len() / 2), 1); break; } from = e } }
    v.sort(); v.dedup_by_key(|x| x.1); v.into_iter().map(|x| x.1).collect()
}
/// Offline interpretation of common Hebrew instructions. Returns None if nothing was understood.
pub fn local(p: &Project, text: &str) -> Option<Spec> {
    let mut s = Spec::default(); let mut under = 0; let (mut cover, mut closing) = (true, true); let mut total = 0;
    let named: Vec<&Person> = p.people.iter().filter(|q| !q.hidden && !q.name.is_empty()).collect();
    let list = |ids: &[u32]| { let n: Vec<String> = ids.iter().map(|i| p.label(*i)).collect(); match n.len() { 0 => String::new(), 1 => n[0].clone(), k => format!("{} ו{}", n[..k - 1].join(", "), n[k - 1]) } };
    let clean = text.replace(['"', '״', '\'', '׳'], ""); let raw_title = text.lines().flat_map(|l| l.split(['.', ','])).find_map(|c| { let c = c.trim(); for k in ["כותרת האלבום", "שם האלבום", "כותרת"] { if let Some(r) = c.strip_prefix(k) { return Some(r.trim_start_matches([':', '-', ' ']).trim_matches(['"', '״', ' ']).to_string()) } } None });
    if let Some(t) = raw_title { if !t.is_empty() { s.title = t; under += 1 } }
    // split into clauses; "ו" before a page word also starts a new one
    let mut cl: Vec<String> = vec![]; for part in clean.split(['\n', '.', ';', ',']) { let mut cur = String::new(); for w in part.split_whitespace() { if !cur.is_empty() && (w.starts_with("ועמוד") || w == "וגם" || w == "ואז" || (w.starts_with('ו') && number(w.trim_start_matches('ו')).is_some())) { cl.push(std::mem::take(&mut cur)); if w == "וגם" || w == "ואז" { continue; } cur.push_str(w.trim_start_matches('ו')); continue; } if !cur.is_empty() { cur.push(' ') } cur.push_str(w) } if !cur.is_empty() { cl.push(cur) } }
    for c in &cl {
        let w: Vec<&str> = c.split_whitespace().collect(); let pg = pages_in(&w); let per = per_in(&w); let has = |k: &[&str]| k.iter().any(|x| c.contains(x)); let ids = names_in(p, c); let n = pg.unwrap_or(1).min(60); let pr = per.unwrap_or(0); let before = under;
        let st = if has(&["סגנון", "עיצוב", "בסגנון"]) { THEMES.iter().position(|t| c.contains(&t.name.replace('׳', ""))).or_else(|| w.iter().find_map(|x| find_theme(x.trim_start_matches('ב')).map(|i| i as usize))).map(|i| i as u16) } else { None };
        if has(&["בלי כריכה", "ללא כריכה", "בלי שער", "ללא שער"]) { cover = false; under += 1; continue; } if has(&["בלי סיום", "ללא סיום", "בלי עמוד סיום", "ללא עמוד סיום"]) { closing = false; under += 1; continue; }
        if has(&["לכל ילד", "לכל הילדים", "כל ילד"]) { let kids: Vec<&&Person> = named.iter().filter(|q| q.role == 1).collect(); if kids.is_empty() { s.notes.push("לא סומנו ילדים במסך האנשים, ולכן נוצרו עמודים לכל האנשים ששמם הוגדר".into()) } for q in if kids.is_empty() { named.iter().collect() } else { kids } { s.sections.push(Section { kind: "person".into(), title: q.name.clone(), people: vec![q.id], pages: n, per: pr, theme: st, ..Default::default() }) } under += 1 }
        else if has(&["לכל משפחה", "לפי משפחות", "לפי משפחה", "לכל המשפחות", "כל משפחה"]) { let f = p.families(); if f.is_empty() { s.notes.push("לא הוגדרו משפחות במסך האנשים".into()) } for x in f { s.sections.push(Section { kind: "family".into(), title: format!("משפחת {x}"), people: p.people.iter().filter(|q| q.family == x && !q.hidden).map(|q| q.id).collect(), pages: n, per: pr, theme: st, ..Default::default() }) } under += 1 }
        else if has(&["לכל אחד", "לכל אדם", "לפי אנשים", "לכל בן משפחה"]) { for q in &named { s.sections.push(Section { kind: "person".into(), title: q.name.clone(), people: vec![q.id], pages: n, per: pr, theme: st, ..Default::default() }) } under += 1 }
        else if ids.len() > 1 && has(&["משותפ", "ביחד", "יחד", "יחדיו"]) { s.sections.push(Section { kind: "together".into(), title: list(&ids), people: ids, mode: Match::All, pages: pg.unwrap_or(if has(&["עמודים"]) { 2 } else { 1 }), per: pr, theme: st, ..Default::default() }); under += 1 }
        else if !ids.is_empty() { for i in ids { s.sections.push(Section { kind: "person".into(), title: p.label(i), people: vec![i], pages: n, per: pr, theme: st, ..Default::default() }) } under += 1 }
        else if has(&["פתיחה", "פותח"]) { s.sections.push(Section { kind: "opening".into(), title: "המשפחה שלנו".into(), pages: n, per: pr, theme: st, ..Default::default() }); under += 1 }
        else if has(&["קבוצתי", "תמונות משפחתיות", "כל המשפחה", "כולם", "משפחתיים"]) { s.sections.push(Section { kind: "group".into(), title: "כולנו יחד".into(), pages: n, per: pr, theme: st, ..Default::default() }); under += 1 }
        else if has(&["לפי אירוע", "לכל אירוע", "לפי תאריכ", "כרונולוג", "לפי חודש"]) { let sel: Vec<usize> = (0..p.photos.len()).filter(|i| p.photos[*i].sel && p.photos[*i].time > 0).collect(); let mut last = String::new(); for e in p.events(&sel).iter().filter(|e| e.len() > 1).take(60) { let t0 = p.photos[e[0]].time; let m = crate::img::month_str(t0); s.sections.push(Section { kind: "event".into(), title: if m == last { String::new() } else { m.clone() }, range: Some((t0, p.photos[*e.last().unwrap()].time + 1)), pages: pg.unwrap_or(e.len().div_ceil(5).min(6)), per: pr, theme: st, ..Default::default() }); last = m } under += 1 }
        else if has(&["סיום", "סיכום"]) { under += 1 } else if has(&["כריכה", "שער"]) { under += 1 }
        else if has(&["שאר", "יתר", "מעורב", "כללי"]) && pg.is_some() { s.sections.push(Section { pages: n, per: pr, theme: st, ..Default::default() }); under += 1 }
        else if let Some(x) = per { s.per = x; under += 1 } else if let Some(x) = pg { if has(&["אלבום", "סך", "סהכ", "בסך"]) || cl.len() == 1 { total = x; under += 1 } }
        if let Some(t) = st { if s.sections.is_empty() || before == under { s.theme = Some(t); under += 1 } }
        if before == under && !["כותרת", "שם האלבום"].iter().any(|k| c.trim().starts_with(k)) && w.len() > 1 { s.notes.push(format!("לא הובן: \"{}\"", c.trim())) }
    }
    if under == 0 { return None; }
    if s.sections.is_empty() { let a = auto_spec(p, total); s.sections = a.sections; return Some(s); }
    s.sections.sort_by_key(|x| x.kind != "opening"); // an opening page always leads
    if cover { s.sections.insert(0, Section { kind: "cover".into(), ..Default::default() }) } if closing { s.sections.push(Section { kind: "closing".into(), ..Default::default() }) }
    let cur: usize = s.sections.iter().map(|x| x.pages).sum(); if total > cur { let e = s.sections.len() - closing as usize; s.sections.insert(e, Section { pages: total - cur, ..Default::default() }) }
    Some(s)
}
