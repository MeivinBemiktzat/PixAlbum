//! Folders, network, secrets and processes on Windows.
use crate::engine::Host;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

pub fn exe_dir() -> PathBuf { std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_default() }
pub fn assets() -> PathBuf { exe_dir().join("assets") }
pub fn user_dir() -> PathBuf { std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(exe_dir).join("PixAlbum") }
pub fn engine() -> PathBuf { exe_dir().join("llm").join("llama-server.exe") }
pub fn memory() -> u64 { let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() }; if unsafe { GlobalMemoryStatusEx(&mut m) }.is_ok() { m.ullTotalPhys } else { 0 } }
static JOB: Mutex<isize> = Mutex::new(0);
/// Starts the engine without a console window, below normal priority, and tied to this program:
/// Windows closes it whenever PixAlbum ends, even after a crash.
pub fn launch(c: &mut Command) -> std::io::Result<Child> { use std::os::windows::{io::AsRawHandle, process::CommandExt}; let c = c.creation_flags(0x0800_0000 | 0x4000).spawn()?; unsafe {
    let Ok(mut j) = JOB.lock() else { return Ok(c) }; if *j == 0 { if let Ok(h) = CreateJobObjectW(None, None) { let mut i = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default(); i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE; let _ = SetInformationJobObject(h, JobObjectExtendedLimitInformation, &i as *const _ as _, std::mem::size_of_val(&i) as u32); *j = h.0 as isize } }
    if *j != 0 { let _ = AssignProcessToJobObject(HANDLE(*j as _), HANDLE(c.as_raw_handle())); } } Ok(c)
}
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
/// Secrets are protected with the Windows account of the current user (DPAPI).
pub fn protect(s: &str, back: bool) -> Option<String> { unsafe {
    let inp: Vec<u8> = if back { s.as_bytes().chunks_exact(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap_or("0"), 16).unwrap_or(0)).collect() } else { s.as_bytes().to_vec() }; if inp.is_empty() { return None; }
    let i = CRYPT_INTEGER_BLOB { cbData: inp.len() as u32, pbData: inp.as_ptr() as *mut u8 }; let mut o = CRYPT_INTEGER_BLOB::default(); if back { CryptUnprotectData(&i, None, None, None, None, 0, &mut o).ok()? } else { CryptProtectData(&i, PCWSTR::null(), None, None, None, 0, &mut o).ok()? }
    let d = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec(); let _ = windows::Win32::Foundation::LocalFree(windows::Win32::Foundation::HLOCAL(o.pbData as _)); if back { String::from_utf8(d).ok() } else { Some(d.iter().map(|b| format!("{b:02x}")).collect()) }
} }
