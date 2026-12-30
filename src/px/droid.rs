//! Android: the parts that go through the Java activity (`android/java`).
use jni::objects::{JByteArray, JClass, JObject, JObjectArray, JString, JValue};
use jni::{sys::jint, JNIEnv};
use sdl3_sys::everything::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering::*};
use std::sync::{Mutex, OnceLock};

static IN: [AtomicI32; 5] = [const { AtomicI32::new(0) }; 5];
static DIRS: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();
static DROPS: Mutex<Vec<String>> = Mutex::new(vec![]);

#[no_mangle]
extern "C" fn SDL_main(_: i32, _: *mut *mut std::ffi::c_char) -> i32 { crate::main(); 0 }
#[no_mangle]
extern "system" fn Java_io_github_meivinbemiktzat_pixalbum_PixActivity_insets(_: JNIEnv, _: JClass, l: jint, t: jint, r: jint, b: jint, kb: jint) { for (a, v) in IN.iter().zip([l, t, r, b, kb]) { a.store(v, Relaxed) } super::win::wake() }
#[no_mangle]
extern "system" fn Java_io_github_meivinbemiktzat_pixalbum_PixActivity_dropped(mut e: JNIEnv, _: JClass, s: JString) { let t: Option<String> = e.get_string(&s).ok().map(|s| s.into()); if let (Some(t), Ok(mut d)) = (t, DROPS.lock()) { d.extend(t.lines().map(String::from)) } super::win::wake() }
/// Pictures that other apps shared with the program.
pub fn drops() -> Vec<String> { DROPS.lock().map(|mut d| std::mem::take(&mut *d)).unwrap_or_default() }
/// Space taken by the system on each side (left, top, right, bottom) and by the keyboard, in pixels.
pub fn insets() -> (f32, f32, f32, f32, f32) { let v = |k: usize| IN[k].load(Relaxed) as f32; (v(0), v(1), v(2), v(3), v(4)) }

/// Runs `f` with the activity. Works from any thread.
fn java<T>(f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<T>) -> Option<T> {
    unsafe { let mut e = JNIEnv::from_raw(SDL_GetAndroidJNIEnv() as _).ok()?; let r = e.with_local_frame(24, |e| { let a = JObject::from_raw(SDL_GetAndroidActivity() as _); f(e, &a) }); if e.exception_check().unwrap_or(false) { let _ = e.exception_describe(); let _ = e.exception_clear(); } r.ok() } }
fn string(e: &mut JNIEnv, o: JObject) -> jni::errors::Result<Option<String>> { if o.is_null() { Ok(None) } else { Ok(Some(e.get_string(&JString::from(o))?.into())) } }
fn get(name: &str) -> Option<String> { java(|e, a| { let o = e.call_method(a, name, "()Ljava/lang/String;", &[])?.l()?; string(e, o) }).flatten() }
fn dirs() -> &'static (PathBuf, PathBuf) { DIRS.get_or_init(|| (get("files").unwrap_or_default().into(), get("libs").unwrap_or_default().into())) }

pub fn assets() -> PathBuf { dirs().0.join("assets") }
pub fn engine() -> PathBuf { dirs().1.join("libllama-server.so") }
pub fn user_dir() -> PathBuf { dirs().0.join("PixAlbum") }
pub fn prepare() -> Result<(), String> { match java(|e, a| { let o = e.call_method(a, "prepare", "()Ljava/lang/String;", &[])?.l()?; string(e, o) }) { Some(None) => Ok(()), Some(Some(e)) => Err(e), None => Err("Java".into()) } }
pub fn open(u: &str) { if let Ok(u) = std::ffi::CString::new(u) { unsafe { SDL_OpenURL(u.as_ptr()); } } }
pub fn pick(kind: u8, title: &str) -> Option<Vec<PathBuf>> {
    let v = java(|e, a| { let s = e.new_string(title)?; let o = e.call_method(a, "pick", "(ILjava/lang/String;)[Ljava/lang/String;", &[JValue::Int(kind as i32), JValue::Object(&s)])?.l()?; let mut v = vec![]; if !o.is_null() { let o = JObjectArray::from(o); for k in 0..e.get_array_length(&o)? { let s = e.get_object_array_element(&o, k)?; let s = e.auto_local(JString::from(s)); let t: String = e.get_string(&s)?.into(); v.push(PathBuf::from(t)) } } Ok(v) })?;
    if v.is_empty() { None } else { Some(v) } }
fn path(name: &str, p: &Path) { java(|e, a| { let s = e.new_string(p.to_string_lossy())?; e.call_method(a, name, "(Ljava/lang/String;)V", &[JValue::Object(&s)])?; Ok(()) }); }
pub fn reveal(p: &Path) { path("reveal", p) }
/// Copies new pictures from a folder that cannot be read directly.
pub fn refresh(p: &Path) { if p.starts_with(dirs().0.join("imports")) { path("refresh", p) } }
/// Hands a finished export over to the place that the user chose.
pub fn deliver(r: Result<PathBuf, String>, out: &Path) -> Result<PathBuf, String> { let ok = r.is_ok(); let e = java(|e, a| { let s = e.new_string(out.to_string_lossy())?; let o = e.call_method(a, "deliver", "(Ljava/lang/String;Z)Ljava/lang/String;", &[JValue::Object(&s), JValue::Bool(ok as u8)])?.l()?; string(e, o) }); match (r, e) { (Ok(_), Some(Some(e))) => Err(e), (Ok(_), None) => Err("השמירה נכשלה".into()), (r, _) => r } }
/// Deletes copied pictures that no project uses any more.
pub fn tidy() { let d = dirs().0.join("imports"); let Ok(l) = std::fs::read_dir(&d) else { return }; let mut t = String::new(); for p in std::fs::read_dir(user_dir().join("projects")).into_iter().flatten().flatten() { for f in ["project.json", "photos.json"] { match std::fs::read_to_string(p.path().join(f)) { Ok(s) => t += &s, Err(e) if e.kind() == std::io::ErrorKind::NotFound => {} Err(_) => return } } } for e in l.flatten() { if !t.contains(&*e.file_name().to_string_lossy()) { let _ = std::fs::remove_dir_all(e.path()); } } }
/// Deletes the program's own copy of a model that was removed from the list.
pub fn drop_model(p: &str) { let p = Path::new(p); if p.starts_with(dirs().0.join("models")) { let _ = std::fs::remove_file(p); } }

pub fn google(method: &str, path: &str, key: &str, body: Option<&str>) -> Result<(u32, String), String> {
    let r = java(|e, a| { let (m, p, k) = (e.new_string(method)?, e.new_string(path)?, e.new_string(key)?); let b = match body { Some(b) => JObject::from(e.byte_array_from_slice(b.as_bytes())?), None => JObject::null() }; let o = e.call_method(a, "google", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;[B)[B", &[JValue::Object(&m), JValue::Object(&p), JValue::Object(&k), JValue::Object(&b)])?.l()?; e.convert_byte_array(JByteArray::from(o)) }).unwrap_or_default();
    match r.as_slice() { b"E1" => Err("פג הזמן בהמתנה לתשובה מ־Google".into()), b"E3" => Err("החיבור המאובטח נכשל. ייתכן שסינון האינטרנט חוסם את השירות".into()), r if r.len() >= 4 => Ok((std::str::from_utf8(&r[..4]).ok().and_then(|s| s.parse().ok()).unwrap_or(0), String::from_utf8_lossy(&r[4..]).into_owned())), _ => Err("אין חיבור לשרתי Google. בדקו את האינטרנט או את הסינון".into()) }
}
pub fn protect(s: &str, back: bool) -> Option<String> {
    if s.is_empty() { return None; } let d: Vec<u8> = if back { s.as_bytes().chunks_exact(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap_or("0"), 16).unwrap_or(0)).collect() } else { s.as_bytes().to_vec() };
    let r = java(|e, a| { let b = e.byte_array_from_slice(&d)?; let o = e.call_method(a, "protect", "([BZ)[B", &[JValue::Object(&b), JValue::Bool(back as u8)])?.l()?; if o.is_null() { Ok(None) } else { e.convert_byte_array(JByteArray::from(o)).map(Some) } })??; if back { String::from_utf8(r).ok() } else { Some(r.iter().map(|b| format!("{b:02x}")).collect()) }
}
