//! Settings of the local AI: the user's own models.
use crate::app::*;
use crate::gfx::*;
use crate::local::{self, LModel};
use crate::ui::*;
use std::path::Path;
use std::time::Instant;

fn gb(n: u64) -> String { let g = n as f64 / 1e9; if g < 1. { format!("{:.0} מ״ב", n as f64 / 1e6) } else { format!("{g:.1} ג״ב") } }
/// Command line check: PixAlbum.exe --ask <model.gguf> <text> [picture.jpg]
pub fn ask(a: &[String]) -> Result<String, String> { let m = local::describe(Path::new(a.first().ok_or("missing model")?))?; let img = a.get(2).and_then(|p| std::fs::read(p).ok()); let r = local::generate(&m, true, "Answer briefly.", a.get(1).map(|s| s.as_str()).unwrap_or("Hello"), None, img.as_deref(), 64); local::stop(); r.map(|(s, t)| format!("{t:.1} tokens/s: {s}")) }

impl App {
    pub fn set_local(&mut self, on: bool) { if self.st.local == on { return; } if self.cr.busy { self.cancel_ai() } self.st.local = on; if !on { self.ltest.clear(); std::thread::spawn(local::stop); } self.save_settings(); if !on { self.load_models(true) } }
    pub fn add_model(&mut self, p: &Path) { match local::describe(p) {
        Err(e) => self.ui.toast(e, true),
        Ok(m) => { let k = m.path.clone(); match self.st.lmodels.iter_mut().find(|x| x.path == k) { Some(x) => { let mm = if x.mm.is_empty() { m.mm.clone() } else { x.mm.clone() }; *x = m; x.mm = mm } None => self.st.lmodels.push(m) } self.st.lmodel = k.clone(); self.save_settings(); self.test_model(k) } } }
    pub fn set_vision(&mut self, p: &Path) {
        let ok = crate::gguf::info(p).is_some_and(|i| i.arch == "clip" || i.kind == "mmproj"); if !ok { self.ui.toast("זה אינו קובץ ראייה. בדרך כלל המילה mmproj מופיעה בשמו", true); return; }
        let k = self.lvis.clone(); if let Some(m) = self.st.lmodels.iter_mut().find(|m| m.path == k) { m.mm = p.to_string_lossy().into_owned(); m.state = 0; self.save_settings(); self.test_model(k) } }
    /// Loads the model and asks for one word, so the user knows at once whether it works here.
    pub fn test_model(&mut self, path: String) {
        if !self.ltest.is_empty() || self.cr.busy { self.ui.toast("המודל עסוק כרגע. נסו שוב כשהפעולה תסתיים", true); return; } let Some(m) = self.st.lmodels.iter().find(|m| m.path == path).cloned() else { return };
        self.ltest = path.clone(); self.ai_t = self.ui.t; let (tx, gpu) = (self.tx.clone(), !self.st.nogpu); std::thread::spawn(move || { let t = Instant::now(); let r = local::generate(&m, gpu, "Answer in one short sentence.", "כתוב ברכה קצרה בעברית.", None, None, 48).map(|r| (t.elapsed().as_secs_f32(), r.1)); tx.send(Msg::LTest(path, r)) }); }
    pub fn tested(&mut self, path: String, r: Result<(f32, f32), String>) {
        if self.ltest != path { return; } self.ltest.clear(); if let Some(m) = self.st.lmodels.iter_mut().find(|m| m.path == path) { match r { Ok((_, v)) => { m.state = 1; m.note = if v < 3. { say("עובד, אך איטי במחשב הזה. מודל קטן יותר יהיה מהיר יותר").into_owned() } else { String::new() }; let s = format!("המודל {} {}", m.name, say("עובד במחשב הזה")); self.ui.toast(s, false) } Err(e) => { m.state = 2; m.note = e.clone(); self.ui.toast(e, true) } } } self.save_settings() }

    pub fn source_card(&mut self, c: R) -> R {
        let p = self.ui.p; self.ui.card(c, 18.); self.ui.g.icon("sparkle", c.right() - 50., c.y + 18., 28., p.ac, 1); self.ui.g.text("מנוע ה־AI", r(c.x + 20., c.y + 18., c.w - 80., 28.), 2, 18., false, Al::Right, false, p.ink); let hw = (c.w - 50.) / 2.; let mut set = None;
        for (k, ic, s, t) in [(0usize, "globe-simple", "Gemini", "דרך האינטרנט"), (1, "cpu", "מודל מקומי", if self.ui.slim { "ללא אינטרנט" } else { "במחשב, ללא אינטרנט" })] { let b = r(c.x + 20. + (1 - k) as f32 * (hw + 10.), c.y + 58., hw, 54.); let on = (k == 1) == self.st.local; let (h, _, cl) = self.ui.press(id("lsrc", k), b); let a = self.ui.anim(id("lsrc", k), h as u8 as f32, 14.); self.ui.g.rr(b, 12., if on { p.soft } else { mixc(p.field, p.hover, a) }); if on { self.ui.g.rr_line(b, 12., p.ac, 1.5) }
            self.ui.g.icon(ic, b.right() - 40., b.y + 14., 26., if on { p.ac } else { p.sub }, 1); self.ui.txt(s, r(b.x + 8., b.y + 6., b.w - 56., 22.), 14.5, true, Al::Right, if on { p.ac } else { p.ink }); self.ui.txt(t, r(b.x + 8., b.y + 28., b.w - 56., 20.), 12.5, false, Al::Right, p.sub); if cl { set = Some(k == 1) } }
        if let Some(v) = set { self.set_local(v) } c
    }
    pub fn local_card(&mut self, x: f32, y: f32, w: f32) -> R {
        let p = self.ui.p; let n = self.st.lmodels.len(); let rh = 66.; let slim = self.ui.slim; let s = say("בחרו כל מודל שיחה בפורמט GGUF שנמצא במחשב. התוכנה מפעילה אותו בעצמה, והוא מחליף את Gemini בתכנון האלבום, בעריכה ובכיתובים."); let dh = self.more(&s, w - 40., 13., 50.); let c = r(x, y, w, 186. + dh + if n == 0 { 74. } else { n as f32 * rh }); self.ui.card(c, 18.); self.ui.g.icon("cpu", c.right() - 50., c.y + 18., 28., p.ac, 1); self.ui.g.text("המודלים שלי", r(c.x + 180., c.y + 18., c.w - 240., 28.), 2, 18., false, Al::Right, false, p.ink);
        if self.ui.btn(id("lm", 0), r(c.x + 18., c.y + 16., 146., 36.), "plus", "הוספת מודל", Bk::Primary) { self.pick(4, 3, "בחירת קובץ מודל (GGUF)".into()) }
        self.ui.para(&s, c.x + 20., c.y + 58., c.w - 40., 13., p.sub); let mut yy = c.y + 120. + dh; let (mut pick, mut del, mut vis) = (None, None, None);
        if n == 0 { self.ui.para(&say("עדיין לא נוסף מודל. לחצו על \"הוספת מודל\", או גררו לכאן קובץ GGUF."), c.x + 20., yy + 12., c.w - 40., 14., p.ink); yy += 74. }
        for k in 0..n { let m: LModel = self.st.lmodels[k].clone(); let b = r(c.x + 14., yy, c.w - 28., rh - 6.); yy += rh; if !self.ui.visible(b) { continue; } let on = m.path == self.st.lmodel; let (h, _, cl) = self.ui.press(id("lrow", k), b); let a = self.ui.anim(id("lrow", k), h as u8 as f32, 14.); self.ui.g.rr(b, 12., if on { p.soft } else { mixc(p.card, p.hover, a) }); if on { self.ui.g.rr_line(b, 12., p.ac, 1.5) }
            let (rx, ry) = (b.right() - 22., b.cy()); self.ui.g.ring(rx, ry, 8., if on { p.ac } else { p.sub }, 1.8); if on { self.ui.g.circle(rx, ry, 4.5, p.ac) }
            let d = r(b.x + 8., ry - 17., 34., 34.); let v = r(b.x + 44., ry - 17., 34., 34.); if self.ui.ibtn(id("ldel", k), d, "trash", "הסרה מהרשימה. הקובץ עצמו לא יימחק", false) { del = Some(k) } if self.ui.ibtn(id("lvis", k), v, "eye", if m.mm.is_empty() { "הוספת קובץ ראייה (mmproj), כדי שהמודל יראה תמונות" } else { "המודל רואה תמונות. לחיצה מחליפה את קובץ הראייה" }, !m.mm.is_empty()) { vis = Some(k) }
            let test = self.ltest == m.path; let (t, col, ic) = if test { (if local::loading() { "טוען" } else { "בבדיקה" }, p.sub, "") } else { match m.state { 1 => ("עובד", p.good, "check-circle"), 2 => ("לא נטען", p.bad, "warning-circle"), _ => ("לא נבדק", p.sub, "question") } }; let sx = v.right() + 8.; if test { self.ui.spinner(sx + 10., ry, 8., p.ac) } else { self.ui.g.icon(ic, sx, ry - 10., 20., col, 0) } if !slim { self.ui.txt(t, r(sx + 26., b.y, 64., b.h), 13., true, Al::Left, col) }
            let tx = sx + if slim { 28. } else { 94. }; let tw = b.right() - 42. - tx; self.ui.txt(&m.name, r(tx, b.y + 8., tw, 24.), 14.5, true, Al::Right, p.ink); let sub = if !test && !m.note.is_empty() { m.note.clone() } else { format!("{}{}{}", if slim { format!("{t}, ") } else { String::new() }, gb(m.size), if m.mm.is_empty() { "" } else { ", רואה תמונות" }) }; self.ui.txt(&sub, r(tx, b.y + 31., tw, 20.), 12.5, false, Al::Right, p.sub); if cl && !d.has(self.ui.i.x, self.ui.i.y) && !v.has(self.ui.i.x, self.ui.i.y) { pick = Some(k) } }
        let hw = (c.w - 50.) / 2.; let mut g = !self.st.nogpu; if self.ui.toggle(id("lm", 1), r(c.right() - 20. - hw, yy + 8., hw, 38.), &say("האצה בכרטיס המסך"), &mut g) { self.st.nogpu = !g; self.save_settings() }
        if self.ltest.is_empty() { if self.ui.btn(id("lm", 2), r(c.x + 20., yy + 8., hw, 38.), "play", "בדיקת המודל", Bk::Soft) { if self.local_model().is_some() { let k = self.st.lmodel.clone(); self.test_model(k) } else { self.ui.toast("הוסיפו קודם מודל", true) } } } else if self.ui.btn(id("lm", 3), r(c.x + 20., yy + 8., hw, 38.), "x", "עצירת הבדיקה", Bk::Ghost) { self.ltest.clear(); std::thread::spawn(local::stop); }
        if let Some(k) = del { let m = self.st.lmodels.remove(k); if self.ltest == m.path { self.ltest.clear() } if self.st.lmodel == m.path { std::thread::spawn(local::stop); self.st.lmodel = self.st.lmodels.first().map(|m| m.path.clone()).unwrap_or_default() } self.save_settings() } else if let Some(k) = vis { self.lvis = self.st.lmodels[k].path.clone(); self.pick(5, 3, "בחירת קובץ ראייה (mmproj)".into()) } else if let Some(k) = pick { let m = self.st.lmodels[k].clone(); if m.path != self.st.lmodel { self.st.lmodel = m.path.clone(); self.save_settings(); if m.state != 1 { self.test_model(m.path) } } } c
    }
    pub fn local_guide(&mut self, c: R) -> f32 {
        let p = self.ui.p; let ram = local::memory(); let g = (ram as f64 / 1073741824.).round() as u64; let best = if g == 0 { say("בחרו קובץ קטן מזיכרון המחשב.").into_owned() } else { format!("{} {g} ג״ב זיכרון, ולכן מומלץ קובץ של עד {} ג״ב.", say("במחשב הזה"), (g / 2).max(1)) };
        let steps = [("משיגים קובץ מודל", "מודל הוא קובץ אחד גדול עם הסיומת gguf. אפשר להוריד אותו פעם אחת מהאתר Hugging Face, או להעתיק ממחשב אחר.".to_string()), ("בוחרים מודל מתאים", format!("חפשו מודל שיחה (Instruct) שיודע עברית. {best} מודל גדול מדויק יותר, וקטן מהיר יותר.")), ("מוסיפים לתוכנה", "לחצו על \"הוספת מודל\" ובחרו את הקובץ. התוכנה תבדוק מיד שהוא עובד.".into()), ("כיתוב לפי התמונה", "יש מודלים שרואים תמונות, ולהם קובץ נוסף עם mmproj בשם. שמרו אותו באותה תיקייה, והוא יזוהה לבד. בלי קובץ כזה הכיתובים נכתבים לפי השמות והתאריך.".into()), ("עובדים כרגיל", "הפעולה הראשונה איטית יותר, כי המודל נטען לזיכרון. אחרי עשר דקות בלי שימוש הזיכרון משתחרר.".into())];
        let gh = 690f32.max(66. + 108. + steps.iter().map(|s| self.ui.g.measure(&say(&s.1), 0, 13.5, false, c.w - 82.).1 + 42.).sum::<f32>()); let c = r(c.x, c.y, c.w, gh); self.ui.card(c, 18.); self.ui.g.icon("book-open-text", c.right() - 50., c.y + 18., 28., p.ac, 1); self.ui.g.text("איך עובדים עם מודל מקומי?", r(c.x + 20., c.y + 18., c.w - 80., 28.), 2, 18., false, Al::Right, false, p.ink); let mut yy = c.y + 66.;
        for (n, (t, s)) in steps.into_iter().enumerate() { self.ui.g.circle(c.right() - 36., yy + 14., 14., p.soft); self.ui.txt(&(n + 1).to_string(), r(c.right() - 50., yy, 28., 28.), 14., true, Al::Center, p.ac); self.ui.txt(t, r(c.x + 20., yy, c.w - 82., 26.), 15., true, Al::Right, p.ink); let h = self.ui.para(&say(&s), c.x + 20., yy + 27., c.w - 82., 13.5, p.sub); yy += h + 42.; }
        if self.ui.btn(id("lm", 4), r(c.x + 20., c.bottom() - 62., c.w - 40., 44.), "globe-simple", "חיפוש מודלים ב־Hugging Face", Bk::Soft) { self.acts.push(Act::Url("https://huggingface.co/models?library=gguf&pipeline_tag=text-generation")) } self.ui.para("לכל מודל רישיון ותוכן משלו, והם באחריות מי שפרסם אותו.", c.x + 20., c.bottom() - 90., c.w - 40., 12.5, p.sub); gh
    }
}
