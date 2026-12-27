//! Runs the user's own GGUF model with the bundled llama.cpp server. Everything stays on this computer.
use crate::engine::{b64, data_dir, exe_dir, request, Host};
use crate::json::J;
use crate::{arr, gguf, obj};
use std::os::windows::{io::AsRawHandle, process::CommandExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering::*};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
type Res<T> = Result<T, String>;

/// A model file chosen by the user. `state`: 0 not checked, 1 works, 2 failed.
#[derive(Clone, Default, PartialEq)]
pub struct LModel { pub path: String, pub mm: String, pub name: String, pub size: u64, pub state: u8, pub note: String }
struct Srv { child: Child, port: u16, key: String, sig: String, ctx: usize, no: u32 }
static SRV: Mutex<Option<Srv>> = Mutex::new(None);
static NO: AtomicU32 = AtomicU32::new(0);
static STATE: AtomicU8 = AtomicU8::new(0);
static JOB: Mutex<isize> = Mutex::new(0);
const STOPPED: &str = "הפעולה בוטלה";

pub fn engine() -> PathBuf { exe_dir().join("llm").join("llama-server.exe") }
pub fn log_path() -> PathBuf { data_dir().join("local-ai.log") }
/// True while the model file is being read into memory.
pub fn loading() -> bool { STATE.load(Relaxed) == 1 }
pub fn memory() -> u64 { let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() }; if unsafe { GlobalMemoryStatusEx(&mut m) }.is_ok() { m.ullTotalPhys } else { 0 } }
/// Stops the engine and frees the memory of the model.
pub fn stop() { if let Ok(mut s) = SRV.lock() { if let Some(mut s) = s.take() { let _ = s.child.kill(); let _ = s.child.wait(); } } STATE.store(0, Relaxed) }

/// Checks a chosen file and describes it.
pub fn describe(p: &Path) -> Res<LModel> {
    let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); let dir = p.parent().unwrap_or(Path::new("")); let f = gguf::first_part(&n); let p = dir.join(&f);
    if !p.exists() { return Err("זהו חלק ממודל שמחולק לכמה קבצים, והחלק הראשון שלו חסר בתיקייה".into()); }
    let i = gguf::info(&p).ok_or("זה אינו קובץ מודל תקין. התוכנה תומכת במודלים בפורמט GGUF")?;
    if i.arch == "clip" || i.kind == "mmproj" { return Err("זהו קובץ ראייה (mmproj). בחרו קודם את קובץ המודל עצמו".into()); }
    if i.kind == "adapter" || i.arch.contains("bert") { return Err("הקובץ הזה אינו מודל שיודע לכתוב טקסט. בחרו מודל שיחה, בדרך כלל עם המילה Instruct בשם".into()); }
    let files: Vec<String> = std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    let part = f.find("00001-of-").map(|k| f[..k].to_string()); let size = files.iter().filter(|x| **x == f || part.as_ref().is_some_and(|q| x.starts_with(q.as_str()) && x.contains("-of-"))).filter_map(|x| std::fs::metadata(dir.join(x)).ok()).map(|m| m.len()).sum();
    let mm = gguf::companion(&f, &files).map(|m| dir.join(m).to_string_lossy().into_owned()).unwrap_or_default();
    Ok(LModel { path: p.to_string_lossy().into_owned(), mm, name: f.trim_end_matches(".gguf").trim_end_matches(".GGUF").into(), size, state: 0, note: String::new() })
}

/// The engine is tied to this program: Windows closes it whenever PixAlbum ends, even after a crash.
fn tie(c: &Child) { unsafe {
    let Ok(mut j) = JOB.lock() else { return }; if *j == 0 { if let Ok(h) = CreateJobObjectW(None, None) { let mut i = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default(); i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE; let _ = SetInformationJobObject(h, JobObjectExtendedLimitInformation, &i as *const _ as _, std::mem::size_of_val(&i) as u32); *j = h.0 as isize } }
    if *j != 0 { let _ = AssignProcessToJobObject(HANDLE(*j as _), HANDLE(c.as_raw_handle())); }
} }
fn secret() -> String { use std::hash::{BuildHasher, Hasher}; (0..3).map(|_| format!("{:016x}", std::collections::hash_map::RandomState::new().build_hasher().finish())).collect() }
fn spawn(m: &LModel, sig: &str, ctx: usize, gpu: bool) -> Res<u32> {
    let port = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map_err(|e| e.to_string())?.port(); let key = secret();
    let (o, e) = std::fs::File::create(log_path()).and_then(|f| Ok((f.try_clone()?, f))).map(|(a, b)| (Stdio::from(a), Stdio::from(b))).unwrap_or((Stdio::null(), Stdio::null()));
    let mut c = Command::new(engine()); c.current_dir(exe_dir().join("llm")).env("LLAMA_API_KEY", &key).stdin(Stdio::null()).stdout(o).stderr(e);
    c.args(["--host", "127.0.0.1", "--port", &port.to_string(), "--offline", "--no-ui", "-np", "1", "-c", &ctx.to_string(), "--reasoning", "off", "--sleep-idle-seconds", "600", "-m", &m.path]);
    if !m.mm.is_empty() { c.args(["--mmproj", &m.mm]); } if !gpu { c.args(["--device", "none", "--no-mmproj-offload"]); }
    // no console window, and below normal priority so the program and the computer stay responsive
    let child = c.creation_flags(0x0800_0000 | 0x4000).spawn().map_err(|e| format!("מנוע ה־AI המקומי לא הופעל ({e})"))?; tie(&child);
    let no = NO.fetch_add(1, Relaxed) + 1; let mut s = SRV.lock().map_err(|e| e.to_string())?; if let Some(mut x) = s.replace(Srv { child, port, key, sig: sig.into(), ctx, no }) { let _ = x.child.kill(); } Ok(no)
}
/// None when the engine was replaced or stopped, Some(true) while it runs.
fn alive(no: u32) -> Option<bool> { let mut s = SRV.lock().ok()?; let s = s.as_mut().filter(|s| s.no == no)?; Some(matches!(s.child.try_wait(), Ok(None))) }
fn why() -> String {
    let t = std::fs::read(log_path()).map(|b| String::from_utf8_lossy(&b).to_lowercase()).unwrap_or_default(); let has = |v: &[&str]| v.iter().any(|x| t.contains(x));
    if has(&["unknown model architecture", "unknown pre-tokenizer"]) { "המנוע שבתוכנה עדיין אינו תומך בסוג המודל הזה" } else if has(&["out of memory", "failed to allocate", "bad allocation", "not enough space", "unable to allocate"]) { "אין מספיק זיכרון למודל הזה. נסו מודל קטן יותר" } else if has(&["corrupted", "not within the file bounds", "invalid magic", "tensor data"]) { "קובץ המודל פגום או לא הורד במלואו" } else if has(&["mmproj", "clip"]) && has(&["mismatch"]) { "קובץ הראייה אינו מתאים למודל" } else { "המודל לא נטען. ייתכן שהקובץ פגום או שאינו נתמך" }.into()
}
/// Makes sure the model is loaded and returns its address.
fn ready(m: &LModel, gpu: bool, need: usize) -> Res<(u16, String, u32)> {
    if !engine().exists() { return Err("מנוע ה־AI המקומי חסר בתיקיית התוכנה. התקינו את פיקסאלבום מחדש".into()); } if !Path::new(&m.path).exists() { return Err("קובץ המודל לא נמצא. ייתכן שהועבר, נמחק או נמצא בכונן שאינו מחובר".into()); }
    let sig = format!("{}|{}|{gpu}", m.path, m.mm); let ctx = [8192, 16384, 32768].into_iter().find(|c| *c >= need).ok_or("ההוראה והפרויקט ארוכים מדי למודל המקומי")?;
    { let mut s = SRV.lock().map_err(|e| e.to_string())?; if let Some(s) = s.as_mut() { if s.sig == sig && s.ctx >= need && matches!(s.child.try_wait(), Ok(None)) { return Ok((s.port, s.key.clone(), s.no)); } } } stop(); STATE.store(1, Relaxed);
    for gpu in if gpu { &[true, false][..] } else { &[false] } {
        let no = spawn(m, &sig, ctx, *gpu)?; let (port, key) = { let s = SRV.lock().map_err(|e| e.to_string())?; s.as_ref().filter(|s| s.no == no).map(|s| (s.port, s.key.clone())).ok_or(STOPPED)? }; let t = Instant::now();
        loop { std::thread::sleep(Duration::from_millis(250)); match alive(no) { None => return Err(STOPPED.into()), Some(false) => break, _ => {} } if let Ok((200, _)) = request(&Host::Local(port, &key), "GET", "/health", None) { STATE.store(2, Relaxed); return Ok((port, key, no)); } if t.elapsed().as_secs() > 1200 { stop(); return Err("טעינת המודל נמשכת יותר מדי זמן. נסו מודל קטן יותר".into()); } }
        if why().starts_with("המנוע") { break; }
    }
    let e = why(); stop(); Err(e)
}
/// Gemini schemas use upper-case type names. Lists get a limit so a small model cannot repeat itself forever.
fn lower(j: J) -> J { match j { J::Obj(v) => { let list = v.iter().any(|(k, x)| k == "type" && x.s() == "ARRAY"); let mut o: Vec<(String, J)> = v.into_iter().map(|(k, x)| { let y = if k == "type" && matches!(x, J::Str(_)) { J::Str(x.s().to_lowercase()) } else { lower(x) }; (k, y) }).collect(); if list { o.push(("maxItems".into(), J::Num(60.))) } J::Obj(o) } J::Arr(v) => J::Arr(v.into_iter().map(lower).collect()), x => x } }
/// One answer of the local model, with its speed in tokens per second.
pub fn generate(m: &LModel, gpu: bool, system: &str, user: &str, schema: Option<J>, img: Option<&[u8]>, max: usize) -> Res<(String, f32)> {
    let img = img.filter(|_| !m.mm.is_empty()); let need = (system.len() + user.len()) / 2 + max + if img.is_some() { 3000 } else { 200 }; let (port, key, no) = ready(m, gpu, need)?; let fmt = schema.map(|s| obj! {"type"=>"json_schema","json_schema"=>obj!{"name"=>"answer","strict"=>true,"schema"=>lower(s)}});
    for merged in [false, true] {
        let text = if merged { format!("{system}\n\n{user}") } else { user.to_string() }; let content = match img { Some(d) => arr![obj!{"type"=>"image_url","image_url"=>obj!{"url"=>format!("data:image/jpeg;base64,{}", b64(d))}}, obj!{"type"=>"text","text"=>text}], None => J::Str(text) };
        let mut ms = vec![]; if !merged { ms.push(obj! {"role"=>"system","content"=>system}) } ms.push(obj! {"role"=>"user","content"=>content}); let mut b = vec![("messages".to_string(), J::Arr(ms)), ("max_tokens".into(), J::Num(max as f64)), ("temperature".into(), J::Num(0.3))]; if let Some(f) = &fmt { b.push(("response_format".into(), f.clone())) }
        let r = request(&Host::Local(port, &key), "POST", "/v1/chat/completions", Some(&J::Obj(b).dump())); let (st, t) = match r { Ok(r) => r, Err(_) => return Err(match alive(no) { None => STOPPED.into(), Some(false) => { let e = why(); stop(); e } _ => "המודל המקומי לא השיב. נסו שוב".to_string() }) };
        let j = J::parse(&t).unwrap_or(J::Null); if st != 200 { let e = j.get("error").get("message").s(); if !merged && e.to_lowercase().contains("system") { continue; } return Err(if e.contains("context") { "ההוראה והפרויקט ארוכים מדי למודל המקומי".into() } else { format!("המודל המקומי החזיר שגיאה: {}", e.chars().take(160).collect::<String>()) }); }
        let c = j.get("choices").at(0); let mut s = c.get("message").get("content").s(); if let Some((_, a)) = s.rsplit_once("</think>") { s = a } if s.trim().is_empty() { return Err("המודל לא החזיר תשובה. נסו לנסח אחרת או לבחור מודל אחר".into()); } if fmt.is_some() && c.get("finish_reason").s() == "length" { return Err("התשובה של המודל נקטעה באמצע. נסו הוראה קצרה יותר או מודל חזק יותר".into()); }
        return Ok((s.trim().into(), j.get("timings").get("predicted_per_second").f(0.)));
    } Err("המודל המקומי אינו מקבל הוראות בפורמט הזה".into())
}
