//! Folders, network, secrets and processes on macOS, Linux and Android.
use crate::engine::Host;
#[cfg(not(target_os = "android"))]
use std::path::PathBuf;
use std::process::{Child, Command};

#[cfg(not(target_os = "android"))]
fn exe_dir() -> PathBuf { std::env::current_exe().and_then(|p| p.canonicalize()).ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_default() }
#[cfg(not(target_os = "android"))]
fn home() -> PathBuf { std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(exe_dir) }
/// Finds a bundled folder: next to the program, in an application bundle, or in an installed package.
#[cfg(not(target_os = "android"))]
fn bundled(n: &str) -> PathBuf { let e = exe_dir(); [e.join(n), e.join("../Resources").join(n), e.join("../share/pixalbum").join(n), e.join("../lib/pixalbum").join(n)].into_iter().find(|p| p.is_dir()).unwrap_or_else(|| e.join(n)) }
#[cfg(not(target_os = "android"))]
pub fn assets() -> PathBuf { bundled("assets") }
#[cfg(not(target_os = "android"))]
pub fn engine() -> PathBuf { bundled("llm").join("llama-server") }
#[cfg(target_os = "macos")]
pub fn user_dir() -> PathBuf { home().join("Library/Application Support/PixAlbum") }
#[cfg(target_os = "linux")]
pub fn user_dir() -> PathBuf { std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(".local/share")).join("PixAlbum") }
#[cfg(target_os = "android")]
pub use super::droid::{assets, engine, protect, user_dir};

#[cfg(target_os = "macos")]
pub fn memory() -> u64 { let mut v = 0u64; let mut n = 8usize; if unsafe { libc::sysctlbyname(c"hw.memsize".as_ptr(), &mut v as *mut _ as _, &mut n, std::ptr::null_mut(), 0) } == 0 { v } else { 0 } }
#[cfg(not(target_os = "macos"))]
pub fn memory() -> u64 { std::fs::read_to_string("/proc/meminfo").ok().and_then(|t| t.lines().find(|l| l.starts_with("MemTotal")).and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())).unwrap_or(0) * 1024 }

/// Starts the engine at a lower priority. It ends together with this program, even after a crash.
#[cfg(not(target_os = "macos"))]
pub fn launch(c: &mut Command) -> std::io::Result<Child> {
    use std::os::unix::process::CommandExt; use std::sync::{mpsc, Mutex, OnceLock};
    // the system ties the engine to the thread that starts it, so one thread stays alive for this
    type Job = (Command, mpsc::Sender<std::io::Result<Child>>); static T: OnceLock<Mutex<mpsc::Sender<Job>>> = OnceLock::new();
    let t = T.get_or_init(|| { let (a, b) = mpsc::channel::<Job>(); std::thread::spawn(move || for (mut c, tx) in b { let _ = tx.send(c.spawn()); }); Mutex::new(a) });
    let mut n = Command::new(c.get_program()); n.args(c.get_args()); for (k, v) in c.get_envs() { if let Some(v) = v { n.env(k, v); } } if let Some(d) = c.get_current_dir() { n.current_dir(d); n.env("LD_LIBRARY_PATH", d); }
    let log = std::fs::File::create(crate::local::log_path()).ok(); let io = |f: &Option<std::fs::File>| f.as_ref().and_then(|f| f.try_clone().ok()).map(std::process::Stdio::from).unwrap_or_else(std::process::Stdio::null); n.stdin(std::process::Stdio::null()).stdout(io(&log)).stderr(io(&log));
    unsafe { n.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL); libc::nice(5); Ok(()) }); } let (tx, rx) = mpsc::channel(); let gone = || std::io::Error::other("launcher"); t.lock().map_err(|_| gone())?.send((n, tx)).map_err(|_| gone())?; rx.recv().map_err(|_| gone())? }
#[cfg(target_os = "macos")]
pub fn launch(c: &mut Command) -> std::io::Result<Child> {
    use std::os::unix::process::CommandExt; unsafe { c.pre_exec(|| { libc::nice(5); Ok(()) }); } let c = c.spawn()?;
    let _ = Command::new("/bin/sh").args(["-c", "while kill -0 $1 && kill -0 $2; do sleep 2; done 2>/dev/null; kill -0 $1 2>/dev/null || kill -9 $2 2>/dev/null", "sh", &std::process::id().to_string(), &c.id().to_string()]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn(); Ok(c) }

const LIMIT: u64 = 30_000_000;
/// Sends one HTTP request. Returns (status, body).
pub fn request(host: &Host, method: &str, path: &str, body: Option<&str>) -> Result<(u32, String), String> {
    let (url, key, val, wait) = match host { Host::Google(k) => { let k: String = k.chars().filter(|c| c.is_ascii_graphic()).collect(); #[cfg(target_os = "android")] return super::droid::google(method, path, &k, body); #[cfg(not(target_os = "android"))] (format!("https://generativelanguage.googleapis.com{path}"), "x-goog-api-key", k, 120) } Host::Local(p, k) => (format!("http://127.0.0.1:{p}{path}"), "authorization", format!("Bearer {k}"), 3600) };
    let local = wait == 3600; let b = ureq::Agent::config_builder().http_status_as_error(false).timeout_connect(Some(std::time::Duration::from_secs(15))).timeout_global(Some(std::time::Duration::from_secs(wait))).user_agent("PixAlbum").max_redirects(0); let b = if local { b.proxy(None) } else { b };
    #[cfg(not(target_os = "android"))] let b = b.tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build());
    let a: ureq::Agent = b.build().into(); let q = ureq::http::Request::builder().method(method).uri(&url).header(key, val).header("content-type", "application/json");
    let r = if let Some(t) = body { q.body(t.to_string()).map_err(|e| e.to_string()).and_then(|q| a.run(q).map_err(net)) } else { q.body(()).map_err(|e| e.to_string()).and_then(|q| a.run(q).map_err(net)) }; let mut r = r?; let st = r.status().as_u16() as u32; let t = r.body_mut().with_config().limit(LIMIT).read_to_vec().map_err(net)?; Ok((st, String::from_utf8_lossy(&t).into_owned()))
}
fn net(e: ureq::Error) -> String { use ureq::Error::*; match &e { Timeout(_) => "פג הזמן בהמתנה לתשובה מ־Google".into(), HostNotFound | ConnectionFailed | Io(_) if !e.to_string().contains("ertificate") => "אין חיבור לשרתי Google. בדקו את האינטרנט, חומת האש או הסינון".into(), _ if e.to_string().to_lowercase().contains("tls") || e.to_string().contains("ertificate") => "החיבור המאובטח נכשל. ייתכן שסינון האינטרנט חוסם את השירות".into(), _ => format!("שגיאת תקשורת ({e})") } }

/// Secrets are encrypted with a key that only the current user of the computer can read.
#[cfg(not(target_os = "android"))]
pub fn protect(s: &str, back: bool) -> Option<String> {
    use ring::{aead::*, rand::{SecureRandom, SystemRandom}}; use std::os::unix::fs::OpenOptionsExt; if s.is_empty() { return None; } let rnd = SystemRandom::new(); let f = user_dir().join(".key");
    let k = match std::fs::read(&f) { Ok(k) if k.len() == 32 => k, _ if back => return None, _ => { let mut k = vec![0u8; 32]; rnd.fill(&mut k).ok()?; let _ = std::fs::remove_file(&f); let mut o = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&f).ok()?; std::io::Write::write_all(&mut o, &k).ok()?; k } }; let key = LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, &k).ok()?);
    if back { let mut d: Vec<u8> = s.as_bytes().chunks_exact(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap_or("0"), 16).unwrap_or(0)).collect(); if d.len() < 28 { return None; } let mut c = d.split_off(12); let n = Nonce::try_assume_unique_for_key(&d).ok()?; let p = key.open_in_place(n, Aad::empty(), &mut c).ok()?; String::from_utf8(p.to_vec()).ok() }
    else { let mut n = [0u8; 12]; rnd.fill(&mut n).ok()?; let mut c = s.as_bytes().to_vec(); key.seal_in_place_append_tag(Nonce::assume_unique_for_key(n), Aad::empty(), &mut c).ok()?; Some(n.iter().chain(&c).map(|b| format!("{b:02x}")).collect()) }
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use super::*;
    /// Needs the network: a wrong key must be refused by the real service, which proves that the secure connection works.
    #[test] #[ignore]
    fn google_answers() { let (s, b) = request(&Host::Google("wrong-key".into()), "GET", "/v1beta/models", None).unwrap(); assert!(s == 400 || s == 401 || s == 403, "{s} {b}"); }
}
