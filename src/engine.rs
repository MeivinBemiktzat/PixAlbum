//! File scanning, photo analysis, storage locations, network and export.
use crate::gfx::*;
use crate::json::J;
use crate::model::*;
use crate::{album, face, img, load, pdf};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::*;

pub fn exe_dir() -> PathBuf { std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_default() }
pub fn assets() -> PathBuf { exe_dir().join("assets") }
pub fn data_dir() -> PathBuf { let d = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(exe_dir).join("PixAlbum"); let _ = std::fs::create_dir_all(d.join("projects")); let _ = std::fs::create_dir_all(d.join("stickers")); d }
pub fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) }
pub fn write_safe(p: &Path, d: &[u8]) -> std::io::Result<()> { let t = p.with_extension("tmp"); std::fs::write(&t, d)?; std::fs::rename(&t, p) }
pub type DecorSrc = Arc<HashMap<String, [String; 3]>>;
/// (category, name) list plus the path data by name.
pub fn load_decor() -> (Vec<(String, String)>, DecorSrc) { let mut l = vec![]; let mut m = HashMap::new(); for q in std::fs::read_to_string(assets().join("decor.txt")).unwrap_or_default().lines() { let p: Vec<&str> = q.split('|').collect(); if p.len() == 5 { if !m.contains_key(p[1]) { l.push((p[0].to_string(), p[1].to_string())); } m.insert(p[1].to_string(), [p[2].to_string(), p[3].to_string(), p[4].to_string()]); } } (l, Arc::new(m)) }
pub fn sticker_path(a: &str) -> PathBuf { let safe = !a.contains("..") && !a.contains(':'); if !safe { return PathBuf::new(); } match a.strip_prefix("user/") { Some(n) => data_dir().join("stickers").join(n), None => assets().join("stickers").join(a) } }

const EXT: [&str; 11] = ["jpg", "jpeg", "png", "bmp", "tif", "tiff", "webp", "heic", "heif", "jfif", "gif"];
pub fn is_image(p: &Path) -> bool { p.extension().is_some_and(|e| { let e = e.to_string_lossy().to_lowercase(); EXT.contains(&&*e) }) }
pub fn scan(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) { if depth > 12 { return; } let Ok(rd) = std::fs::read_dir(dir) else { return }; let mut v: Vec<_> = rd.flatten().collect(); v.sort_by_key(|e| e.file_name()); for e in v { let Ok(t) = e.file_type() else { continue }; let p = e.path(); let n = e.file_name(); let n = n.to_string_lossy(); if t.is_dir() { if !n.starts_with(['.', '$']) { scan(&p, out, depth + 1) } } else if is_image(&p) && !n.starts_with("._") { out.push(p) } } }
pub fn stat(p: &Path) -> (i64, u64) { std::fs::metadata(p).map(|m| (m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0), m.len())).unwrap_or((0, 0)) }
/// Full analysis of one file. Never fails: unreadable files are marked `bad`.
pub fn analyze(m: Option<&face::Models>, path: &str) -> Photo {
    let p = Path::new(path); let (mtime, size) = stat(p); let mut o = Photo { path: path.into(), mtime, size, orient: 1, best: true, ..Default::default() };
    let mut head = vec![]; { use std::io::Read; if let Ok(f) = std::fs::File::open(p) { let _ = f.take(512 * 1024).read_to_end(&mut head); } }
    let (or, t) = img::exif(&head); let jpg = head.starts_with(&[0xff, 0xd8]); o.orient = if jpg { or } else { 1 }; o.time = if t != 0 { t } else { mtime };
    let Ok((w, h)) = load::size(p) else { o.bad = true; o.done = true; return o };
    let (w, h) = if o.orient >= 5 { (h, w) } else { (w, h) }; o.w = w; o.h = h; if w < 32 || h < 32 { o.bad = true; o.done = true; return o; }
    match load::decode(p, o.orient, 1200) { Ok(x) => { let im = load::rgb(&x); drop(x); o.q = img::quality(&im); if let Some(m) = m { o.faces = m.analyze(&im) } } Err(_) => o.bad = true }
    o.done = true; o.compute_score(); o
}
pub struct Prog { pub done: AtomicUsize, pub total: AtomicUsize, pub stop: AtomicBool }
impl Prog { pub fn new(n: usize) -> Arc<Prog> { Arc::new(Prog { done: 0.into(), total: n.into(), stop: false.into() }) } }

// ---------------------------------------------------------------- export
#[derive(Clone)]
pub struct ExportOpt { pub dpi: f32, pub bleed: f32, pub marks: bool, pub spreads: bool, pub fmt: u8, /// 0 pdf, 1 jpg, 2 png
    pub from: usize, pub to: usize, pub out: PathBuf, pub quality: f32 }
/// Renders one page (trim + bleed) to pixels. Uses its own software target, independent of the screen.
pub fn render_page(p: &Project, w: f32, h: f32, pg: &Page, dpi: f32, bleed: f32, decor: DecorSrc) -> Result<Pix> { unsafe {
    let ppm = dpi / 25.4; let (pw, ph) = (((w + 2. * bleed) * ppm).round() as u32, ((h + 2. * bleed) * ppm).round() as u32); let f = load::wic()?; let bmp = f.CreateBitmap(pw, ph, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?; let d = d2d()?;
    let rt: ID2D1RenderTarget = d.CreateWicBitmapRenderTarget(&bmp, &D2D1_RENDER_TARGET_PROPERTIES { r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT, pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96., dpiY: 96., usage: D2D1_RENDER_TARGET_USAGE_NONE, minLevel: D2D1_FEATURE_LEVEL_DEFAULT })?;
    let mut g = Gfx::new(d, rt, &assets(), decor)?; g.rt.BeginDraw(); g.rt.Clear(Some(&cf(0xffffffff)));
    let (sx, sy) = (pw as f32 / (w + 2. * bleed), ph as f32 / (h + 2. * bleed)); g.set(windows::Foundation::Numerics::Matrix3x2 { M11: sx, M12: 0., M21: 0., M22: sy, M31: bleed * sx, M32: bleed * sy });
    let mut photo = |g: &mut Gfx, i: i32, need: f32, fi: u8| { let q = p.photos.get(i as usize)?; let a = q.aspect(); let long = need * a.max(1. / a) * 1.02; let mut x = load::decode(Path::new(&q.path), q.orient, (long as u32).clamp(64, 9000)).ok()?; load::filter(&mut x, fi); g.bitmap(&x) };
    let mut st = |g: &mut Gfx, a: &str, px: f32| load::sticker(&sticker_path(a), (px as u32).clamp(32, 2400)).ok().and_then(|x| g.bitmap(&x));
    let mut bg = |g: &mut Gfx, b: &Bg, w: f32, h: f32, _: f32| { let ph_ = p.photos.get(b.photo.max(0) as usize).map(|q| (Path::new(&q.path), q.orient)); g.bitmap(&load::background(b, w, h, bleed, pw, ph, if b.photo >= 0 { ph_ } else { None })) };
    g.page(pg, w, h, ppm, bleed, &mut Images { photo: &mut photo, sticker: &mut st, bg: &mut bg }, None); g.rt.EndDraw(None, None)?;
    let mut o = vec![0u8; pw as usize * ph as usize * 4]; bmp.CopyPixels(std::ptr::null(), pw * 4, &mut o)?; Ok(Pix { w: pw, h: ph, d: o })
} }
fn blank(w: u32, h: u32) -> Pix { Pix { w, h, d: vec![255; (w * h * 4) as usize] } }
/// Right-to-left binding: the lower page number is on the right side.
fn join(right: &Pix, left: &Pix) -> Pix { let (w, h) = (left.w + right.w, right.h); let mut d = Vec::with_capacity((w * h * 4) as usize); for y in 0..h as usize { for p in [left, right] { let r = p.w as usize * 4; d.extend_from_slice(&p.d[y * r..(y + 1) * r]) } } Pix { w, h, d } }
pub fn export(p: &Project, o: &ExportOpt, pr: &Prog, decor: DecorSrc) -> std::result::Result<PathBuf, String> {
    let a = p.album.as_ref().ok_or("אין אלבום לייצוא")?; let to = o.to.min(a.pages.len()); let from = o.from.min(to); if from >= to { return Err("טווח העמודים ריק".into()); }
    // a sheet is (right page, left page) or a single page
    let sheets: Vec<(usize, Option<usize>)> = if o.spreads { let mut v = vec![]; let mut i = from; if i == 0 { v.push((0, None)); i = 1 } while i < to { v.push((i, if i + 1 < to { Some(i + 1) } else { None })); i += 2 } v } else { (from..to).map(|i| (i, None)).collect() };
    pr.total.store(sheets.len(), Relaxed); let err = |e: std::io::Error| match e.raw_os_error() { Some(32) | Some(33) => "הקובץ פתוח בתוכנה אחרת. סגרו אותו ונסו שוב".to_string(), Some(112) => "אין די מקום בכונן".into(), Some(5) => "אין הרשאת כתיבה למיקום שנבחר".into(), _ => format!("שגיאת כתיבה: {e}") };
    let tmp = o.out.with_extension("part"); let mut doc = if o.fmt == 0 { Some(pdf::Pdf::new(std::io::BufWriter::new(std::fs::File::create(&tmp).map_err(err)?), &a.title).map_err(err)?) } else { std::fs::create_dir_all(&o.out).map_err(err)?; None };
    let one = |i: usize, bleed: f32| render_page(p, a.w, a.h, &a.pages[i], o.dpi, bleed, decor.clone()).map_err(|e| format!("עיבוד עמוד {} נכשל: {}", i + 1, e.message()));
    // pages are rendered two at a time, written in order
    for ch in sheets.chunks(2) {
        if pr.stop.load(Relaxed) { drop(doc); let _ = std::fs::remove_file(&tmp); return Err("הייצוא בוטל".into()); }
        let done: Vec<std::result::Result<(Vec<u8>, u32, u32, f32, f32), String>> = std::thread::scope(|s| { let hs: Vec<_> = ch.iter().map(|&(x, y)| { let one = &one; s.spawn(move || { let pair = o.spreads && x > 0; let b = if pair { 0. } else { o.bleed };
            let mut im = one(x, b)?; let mut w = a.w; if pair { let l = match y { Some(y) => one(y, 0.)?, None => blank(im.w, im.h) }; im = join(&im, &l); w *= 2. }
            let j = load::encode(&im, o.fmt == 2, o.quality, o.dpi as f64).map_err(|e| format!("קידוד התמונה נכשל: {}", e.message()))?; let r = Ok((j, im.w, im.h, w, b)); pr.done.fetch_add(1, Relaxed); r }) }).collect(); hs.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("שגיאה פנימית".into()))).collect() });
        for (k, d) in done.into_iter().enumerate() { let (j, pw, ph, w, b) = d.inspect_err(|_| { let _ = std::fs::remove_file(&tmp); })?; match &mut doc { Some(q) => q.page(&j, pw, ph, w, a.h, b, o.marks).map_err(err)?, None => { let (x, y) = ch[k]; let n = match y { Some(y) => format!("עמודים {:03}-{:03}", x + 1, y + 1), None => format!("עמוד {:03}", x + 1) }; std::fs::write(o.out.join(format!("{n}.{}", if o.fmt == 2 { "png" } else { "jpg" })), j).map_err(err)? } } }
    }
    if let Some(q) = doc { q.finish().map_err(err)?; let _ = std::fs::remove_file(&o.out); std::fs::rename(&tmp, &o.out).map_err(err)? } Ok(o.out.clone())
}

// ---------------------------------------------------------------- network and secrets
/// Where a request goes: Google (key), or the model server on this computer (port, key).
pub enum Host<'a> { Google(&'a str), Local(u16, &'a str) }
fn http(method: &str, path: &str, key: &str, body: Option<&str>) -> std::result::Result<(u32, String), String> { request(&Host::Google(key), method, path, body) }
/// Sends one HTTP request. Returns (status, body).
pub fn request(host: &Host, method: &str, path: &str, body: Option<&str>) -> std::result::Result<(u32, String), String> { unsafe {
    let (name, port, local, hd) = match host { Host::Google(k) => (w!("generativelanguage.googleapis.com"), INTERNET_DEFAULT_HTTPS_PORT, false, format!("x-goog-api-key: {}", k.chars().filter(|c| c.is_ascii_graphic()).collect::<String>())), Host::Local(p, k) => (w!("127.0.0.1"), *p, true, format!("Authorization: Bearer {k}")) };
    struct H(*mut core::ffi::c_void); impl Drop for H { fn drop(&mut self) { if !self.0.is_null() { unsafe { let _ = WinHttpCloseHandle(self.0); } } } }
    let net = |e: u32| -> String { match e { 12002 => "פג הזמן בהמתנה לתשובה מ־Google".into(), 12007 | 12029 => "אין חיבור לשרתי Google. בדקו את האינטרנט, חומת האש או הסינון".into(), 12175 | 12157 => "החיבור המאובטח נכשל. ייתכן שסינון האינטרנט חוסם את השירות".into(), _ => format!("שגיאת תקשורת ({e})") } };
    let s = H(WinHttpOpen(w!("PixAlbum"), if local { WINHTTP_ACCESS_TYPE_NO_PROXY } else { WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY }, PCWSTR::null(), PCWSTR::null(), 0)); if s.0.is_null() { return Err(net(windows::Win32::Foundation::GetLastError().0)); } let _ = WinHttpSetTimeouts(s.0, 10000, 15000, 30000, if local { 3_600_000 } else { 120000 });
    let c = H(WinHttpConnect(s.0, name, port, 0)); if c.0.is_null() { return Err(net(windows::Win32::Foundation::GetLastError().0)); }
    let r = H(WinHttpOpenRequest(c.0, &HSTRING::from(method), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), if local { WINHTTP_OPEN_REQUEST_FLAGS(0) } else { WINHTTP_FLAG_SECURE })); if r.0.is_null() { return Err(net(windows::Win32::Foundation::GetLastError().0)); }
    let hd: Vec<u16> = format!("Content-Type: application/json\r\n{hd}\r\n").encode_utf16().collect(); let b = body.unwrap_or("").as_bytes();
    WinHttpSendRequest(r.0, Some(&hd), if b.is_empty() { None } else { Some(b.as_ptr() as _) }, b.len() as u32, b.len() as u32, 0).map_err(|e| net(e.code().0 as u32 & 0xffff))?; WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(|e| net(e.code().0 as u32 & 0xffff))?;
    let mut st = 0u32; let mut n = 4u32; WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut st as *mut _ as _), &mut n, std::ptr::null_mut()).map_err(|e| net(e.code().0 as u32 & 0xffff))?;
    let mut o = vec![]; loop { let mut buf = [0u8; 16384]; let mut got = 0; WinHttpReadData(r.0, buf.as_mut_ptr() as _, buf.len() as u32, &mut got).map_err(|e| net(e.code().0 as u32 & 0xffff))?; if got == 0 || o.len() > 30_000_000 { break; } o.extend_from_slice(&buf[..got as usize]) } Ok((st, String::from_utf8_lossy(&o).into_owned()))
} }
fn api_err(st: u32, body: &str) -> String { let j = J::parse(body).unwrap_or(J::Null); let e = j.get("error"); let m = e.get("message").s(); let why = e.get("details").arr().iter().map(|d| d.get("reason").s()).find(|s| !s.is_empty()).unwrap_or("");
    match (st, why) { (_, "API_KEY_INVALID") | (401, _) => "המפתח אינו תקין. בדקו שהועתק במלואו. מפתח חדש עשוי להיכנס לתוקף רק אחרי כדקה".into(), (403, _) => "המפתח אינו מורשה להשתמש ב־Gemini. ייתכן שצריך להגדיר לו הגבלה ל־Gemini API בלבד ב־AI Studio".into(), (404, _) => "מודל ה־AI שנבחר אינו זמין. בחרו מודל אחר במסך ההגדרות".into(), (429, _) => "הגעתם למכסת השימוש של Google. נסו שוב מאוחר יותר או בחרו מודל אחר".into(), (500..=599, _) => "השירות של Google עמוס כרגע. נסו שוב בעוד רגע".into(), (400, _) if m.contains("location") => "השירות אינו זמין באזור שלכם".into(), _ => format!("Google החזירה שגיאה {st}: {}", m.chars().take(160).collect::<String>()) } }
/// A Gemini model as the user sees it. `state`: 0 unknown, 1 available, 2 not available, 3 available but its quota is used up.
#[derive(Clone, Default)]
pub struct GModel { pub id: String, pub name: String, pub state: u8, pub note: String, pub t: i64, pub fresh: bool }
/// Checks with one tiny request (the word OK) whether the key may really use the model.
pub fn probe(key: &str, model: &str) -> (u8, String) {
    use crate::{arr, obj}; let body = obj! {"contents"=>arr![obj!{"role"=>"user","parts"=>arr![obj!{"text"=>"OK"}]}],"generationConfig"=>obj!{"maxOutputTokens"=>16}}.dump();
    match http("POST", &format!("/v1beta/models/{model}:generateContent"), key, Some(&body)) { Ok((st, b)) => verdict(st, &b), Err(e) => (0, e) }
}
fn verdict(st: u32, body: &str) -> (u8, String) {
    let m = J::parse(body).map(|j| j.get("error").get("message").string()).unwrap_or_default(); let low = m.to_lowercase();
    // A plan without access is reported as a quota whose limit is zero.
    let zero = m.split("limit: 0").skip(1).any(|x| !x.starts_with(|c: char| c.is_ascii_digit()) && !(x.starts_with('.') && x[1..].starts_with(|c: char| c.is_ascii_digit())));
    match st {
        200 => (1, String::new()),
        429 if zero => (2, "לא כלול בתוכנית הנוכחית של המפתח. ייתכן שנדרש חיוב".into()),
        429 => (3, "אפשר לנסות שוב מאוחר יותר".into()),
        404 => (2, "Google אינה מציעה אותו למפתח הזה".into()),
        400 if low.contains("api key") => (0, "המפתח לא אושר".into()),
        400 if low.contains("location") => (2, "אינו זמין באזור שלכם".into()),
        400 if low.contains("billing") => (2, "נדרש חיוב פעיל בחשבון Google".into()),
        400 => (2, "אינו מתאים לפעולות של התוכנה".into()),
        401 => (0, "המפתח לא אושר".into()), 403 => (2, "למפתח אין הרשאה למודל הזה".into()),
        _ => (0, "Google לא החזירה תשובה ברורה".into()),
    }
}
/// Lists the models usable for text generation, best default first.
pub fn models(key: &str) -> std::result::Result<Vec<GModel>, String> {
    let mut v: Vec<GModel> = vec![]; let mut tok = String::new();
    for _ in 0..5 { let (st, b) = http("GET", &format!("/v1beta/models?pageSize=200{}", if tok.is_empty() { String::new() } else { format!("&pageToken={tok}") }), key, None)?; if st != 200 { return Err(api_err(st, &b)); } let j = J::parse(&b).ok_or("תשובה לא מובנת מ־Google")?;
        for m in j.get("models").arr() { let n = m.get("name").s().trim_start_matches("models/"); if n.starts_with("gemini") && m.get("supportedGenerationMethods").arr().iter().any(|x| x.s() == "generateContent") && !["image", "tts", "audio", "live", "embedding", "robotics", "computer", "vision"].iter().any(|x| n.contains(x)) { let d = m.get("displayName").s(); if !v.iter().any(|x| x.id == n) { v.push(GModel { id: n.into(), name: if d.is_empty() { n } else { d }.into(), ..Default::default() }) } } } tok = j.get("nextPageToken").string(); if tok.is_empty() { break; } }
    if v.is_empty() { return Err("המפתח תקין, אך לא נמצאו עבורו מודלים מתאימים".into()); }
    let rank = |n: &str| { let ver: f32 = n.split('-').nth(1).and_then(|x| x.parse().ok()).unwrap_or(0.); let fam = if n == "gemini-flash-latest" { 3 } else if n.contains("lite") { 1 } else if n.contains("flash") { 2 } else { 0 }; let pre = n.contains("preview") || n.contains("exp"); (std::cmp::Reverse(fam), pre, std::cmp::Reverse((ver * 100.) as i32), n.to_string()) }; v.sort_by_key(|n| rank(&n.id)); Ok(v)
}
/// The AI the user chose: Gemini, or a model that runs on this computer.
pub enum Ai { Gemini { key: String, model: String }, Local { m: crate::local::LModel, gpu: bool } }
impl Ai { pub fn ask(&self, system: &str, user: &str, schema: Option<J>, img: Option<&[u8]>) -> std::result::Result<String, String> { match self { Ai::Gemini { key, model } => generate(key, model, system, user, schema, img), Ai::Local { m, gpu } => { let max = if schema.is_some() { 4096 } else { 400 }; crate::local::generate(m, *gpu, system, user, schema, img, max).map(|r| r.0) } } } }
/// One generation call returning the model's text. `img` is attached only when the user approved it.
fn generate(key: &str, model: &str, system: &str, user: &str, schema: Option<J>, img: Option<&[u8]>) -> std::result::Result<String, String> {
    use crate::{arr, obj}; let mut parts = vec![obj! {"text"=>user}]; if let Some(d) = img { parts.push(obj! {"inlineData"=>obj!{"mimeType"=>"image/jpeg","data"=>b64(d)}}) }
    let mut cfg = vec![("temperature".to_string(), J::Num(0.4))]; if let Some(s) = schema { cfg.push(("responseMimeType".into(), J::from("application/json"))); cfg.push(("responseSchema".into(), s)) }
    let body = obj! {"systemInstruction"=>obj!{"parts"=>arr![obj!{"text"=>system}]},"contents"=>arr![obj!{"role"=>"user","parts"=>parts}],"generationConfig"=>J::Obj(cfg)}.dump();
    let m: String = model.chars().filter(|c| c.is_ascii_alphanumeric() || "-._".contains(*c)).collect(); let (st, b) = http("POST", &format!("/v1beta/models/{m}:generateContent"), key, Some(&body))?; if st != 200 { return Err(api_err(st, &b)); }
    let j = J::parse(&b).ok_or("תשובה לא מובנת מ־Google")?; let c = j.get("candidates").at(0); let t: String = c.get("content").get("parts").arr().iter().filter(|p| !p.get("thought").b(false)).map(|p| p.get("text").s()).collect(); if t.trim().is_empty() { Err("המודל לא החזיר תשובה. נסו לנסח את ההוראה אחרת".into()) } else { Ok(t) }
}
pub fn b64(d: &[u8]) -> String { let t = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"; let mut o = String::with_capacity(d.len() * 4 / 3 + 4); for c in d.chunks(3) { let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32; for i in 0..4 { o.push(if i <= c.len() { t[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }) } } o }
/// Secrets are protected with the Windows account of the current user (DPAPI).
pub fn protect(s: &str, back: bool) -> Option<String> { unsafe {
    let inp: Vec<u8> = if back { s.as_bytes().chunks_exact(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap_or("0"), 16).unwrap_or(0)).collect() } else { s.as_bytes().to_vec() }; if inp.is_empty() { return None; }
    let i = CRYPT_INTEGER_BLOB { cbData: inp.len() as u32, pbData: inp.as_ptr() as *mut u8 }; let mut o = CRYPT_INTEGER_BLOB::default(); if back { CryptUnprotectData(&i, None, None, None, None, 0, &mut o).ok()? } else { CryptProtectData(&i, PCWSTR::null(), None, None, None, 0, &mut o).ok()? }
    let d = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec(); let _ = windows::Win32::Foundation::LocalFree(windows::Win32::Foundation::HLOCAL(o.pbData as _)); if back { String::from_utf8(d).ok() } else { Some(d.iter().map(|b| format!("{b:02x}")).collect()) }
} }

/// Command line: PixAlbum.exe --auto <folder> <out.pdf> [instructions] — sorts, builds and exports without a window.
pub fn auto(a: &[String]) -> std::result::Result<String, String> {
    let dir = Path::new(a.first().ok_or("missing folder")?); let out = PathBuf::from(a.get(1).ok_or("missing output")?); let mut files = vec![]; scan(dir, &mut files, 0); let m = face::Models::load(&assets().join("models")).map_err(|e| e.to_string())?;
    let nx = AtomicUsize::new(0); let res = std::sync::Mutex::new(vec![]); std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2) { s.spawn(|| loop { let i = nx.fetch_add(1, Relaxed); if i >= files.len() { break; } let p = analyze(Some(&m), &files[i].to_string_lossy()); res.lock().unwrap().push((i, p)); }); });
    let mut r = res.into_inner().unwrap(); r.sort_by_key(|x| x.0); let mut p = Project { name: dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), photos: r.into_iter().map(|x| x.1).collect(), strict: 0.3, ..Default::default() }; p.regroup(); p.cluster_people(); p.autoselect();
    let prompt = a.get(2).cloned().unwrap_or_default(); let spec = crate::plan::local(&p, &prompt).unwrap_or_else(|| album::auto_spec(&p, 0)); let th = a.get(3).and_then(|x| x.parse().ok()).unwrap_or(0); let (al, notes) = album::build(&p, &spec, 300., 300., th, 3, 2); let n = al.pages.len(); p.album = Some(al);
    let dpi = a.get(4).and_then(|x| x.parse().ok()).unwrap_or(300.); let (_, d) = load_decor(); export(&p, &ExportOpt { dpi, bleed: 3., marks: true, spreads: false, fmt: 0, from: 0, to: n, out, quality: 0.95 }, &Prog::new(0), d)?;
    Ok(format!("{} photos, {} people, {n} pages, notes: {}", p.photos.len(), p.people.len(), notes.join("; ")))
}
