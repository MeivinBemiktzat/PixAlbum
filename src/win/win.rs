//! Window, message loop, dialogs and clipboard.
use super::gfx::d2d;
use crate::app::App;
use crate::engine::*;
use crate::gfx::*;
use crate::ui::*;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::Common::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static HW: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
fn hwnd() -> HWND { HWND(HW.load(std::sync::atomic::Ordering::Relaxed) as _) }
/// Makes the window draw again; called from background threads.
pub fn wake() { unsafe { let _ = PostMessageW(hwnd(), WM_APP, WPARAM(0), LPARAM(0)); } }

struct Host { app: App, hrt: ID2D1HwndRenderTarget, f: ID2D1Factory, last: std::time::Instant, live: bool }
thread_local! { static INP: RefCell<Input> = RefCell::new(Input::default()); static DIRTY: Cell<bool> = const { Cell::new(true) }; static CUR: Cell<u8> = const { Cell::new(0) }; static DPI: Cell<f32> = const { Cell::new(96.) }; static HOST: Cell<*mut Host> = const { Cell::new(std::ptr::null_mut()) }; static BUSY: Cell<bool> = const { Cell::new(false) }; static TRACK: Cell<bool> = const { Cell::new(false) }; }

fn mk_rt(f: &ID2D1Factory, h: HWND, dpi: f32) -> Result<ID2D1HwndRenderTarget> { unsafe { let mut q = RECT::default(); GetClientRect(h, &mut q)?; f.CreateHwndRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES { r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT, pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE }, dpiX: dpi, dpiY: dpi, usage: D2D1_RENDER_TARGET_USAGE_NONE, minLevel: D2D1_FEATURE_LEVEL_DEFAULT }, &D2D1_HWND_RENDER_TARGET_PROPERTIES { hwnd: h, pixelSize: D2D_SIZE_U { width: (q.right as u32).max(8), height: (q.bottom as u32).max(8) }, presentOptions: D2D1_PRESENT_OPTIONS_NONE }) } }
impl Host {
    fn render(&mut self) { unsafe {
        let h = hwnd(); if IsIconic(h).as_bool() { self.live = false; return; } let mut q = RECT::default(); let _ = GetClientRect(h, &mut q); let dpi = DPI.get(); let s = self.hrt.GetPixelSize(); let (w, hh) = ((q.right as u32).max(8), (q.bottom as u32).max(8)); if s.width != w || s.height != hh { let _ = self.hrt.Resize(&D2D_SIZE_U { width: w, height: hh }); }
        self.hrt.SetDpi(dpi, dpi); self.app.scale = dpi / 96.; self.app.ui.i = INP.with(|i| { let mut i = i.borrow_mut(); let c = i.clone(); i.clear(); c }); let dt = self.last.elapsed().as_secs_f32(); self.last = std::time::Instant::now(); let dt = if self.live { dt } else { 0.016 };
        self.hrt.BeginDraw(); self.app.ui.g.set(ID); self.live = self.app.frame(w as f32 * 96. / dpi, hh as f32 * 96. / dpi, dt); CUR.set(self.app.ui.cursor); set_cursor();
        if self.hrt.EndDraw(None, None).is_err() { if let Ok(n) = mk_rt(&self.f, h, dpi) { self.hrt = n; if let Ok(b) = self.hrt.cast() { let _ = self.app.ui.g.retarget(b); } self.app.cache.clear(); self.live = true } }
    } }
}
fn set_cursor() { unsafe { let c = match CUR.get() { 1 => IDC_HAND, 2 => IDC_IBEAM, 3 => IDC_SIZEALL, 4 => IDC_SIZENWSE, 5 => IDC_SIZENESW, 6 => IDC_SIZEWE, 7 => IDC_SIZENS, _ => IDC_ARROW }; if let Ok(c) = LoadCursorW(None, c) { SetCursor(c); } } }
fn paint_now() { let p = HOST.get(); if p.is_null() || BUSY.get() { return; } BUSY.set(true); DIRTY.set(false); unsafe { (*p).render() } BUSY.set(false) }

extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let xy = || ((l.0 & 0xffff) as i16 as f32 * 96. / DPI.get(), ((l.0 >> 16) & 0xffff) as i16 as f32 * 96. / DPI.get()); let inp = |f: &mut dyn FnMut(&mut Input)| { INP.with(|i| f(&mut i.borrow_mut())); DIRTY.set(true) }; let down = |k: VIRTUAL_KEY| GetKeyState(k.0 as i32) < 0;
    match m {
        WM_MOUSEMOVE => { let (x, y) = xy(); inp(&mut |i| { i.x = x; i.y = y; i.shift = down(VK_SHIFT); i.ctrl = down(VK_CONTROL) }); if !TRACK.get() { TRACK.set(true); let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); } LRESULT(0) }
        WM_MOUSELEAVE => { TRACK.set(false); inp(&mut |i| if !i.down { i.x = -1e4; i.y = -1e4 }); LRESULT(0) }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { SetCapture(h); let (x, y) = xy(); inp(&mut |i| { i.x = x; i.y = y; i.down = true; i.press = true; i.dbl = m == WM_LBUTTONDBLCLK; i.shift = down(VK_SHIFT); i.ctrl = down(VK_CONTROL) }); paint_now(); LRESULT(0) }
        WM_LBUTTONUP => { let _ = ReleaseCapture(); let (x, y) = xy(); inp(&mut |i| { i.x = x; i.y = y; i.down = false; i.release = true }); paint_now(); LRESULT(0) }
        WM_CAPTURECHANGED => { inp(&mut |i| if i.down { i.down = false; i.release = true }); LRESULT(0) }
        WM_RBUTTONDOWN => { let (x, y) = xy(); inp(&mut |i| { i.x = x; i.y = y; i.rpress = true }); paint_now(); LRESULT(0) }
        WM_MOUSEWHEEL => { let d = ((w.0 >> 16) & 0xffff) as i16 as f32 / 120.; inp(&mut |i| { i.wheel += d; i.ctrl = w.0 & 8 != 0; i.shift = w.0 & 4 != 0 }); LRESULT(0) }
        WM_KEYDOWN | WM_SYSKEYDOWN => { let (c, s, a) = (down(VK_CONTROL), down(VK_SHIFT), down(VK_MENU)); inp(&mut |i| { i.ctrl = c; i.shift = s; i.alt = a; i.keys.push((w.0 as u16, c, s)) }); if m == WM_SYSKEYDOWN { DefWindowProcW(h, m, w, l) } else { LRESULT(0) } }
        WM_KEYUP | WM_SYSKEYUP => { let (c, s, a) = (down(VK_CONTROL), down(VK_SHIFT), down(VK_MENU)); inp(&mut |i| { i.ctrl = c; i.shift = s; i.alt = a }); DefWindowProcW(h, m, w, l) }
        WM_CHAR => { inp(&mut |i| i.chars.push(w.0 as u16)); LRESULT(0) }
        WM_DROPFILES => { let d = HDROP(w.0 as _); let n = DragQueryFileW(d, u32::MAX, None); let mut v = vec![]; for k in 0..n { let ln = DragQueryFileW(d, k, None) as usize; let mut b = vec![0u16; ln + 1]; DragQueryFileW(d, k, Some(&mut b)); v.push(String::from_utf16_lossy(&b[..ln])) } DragFinish(d); inp(&mut |i| i.drops.append(&mut v)); LRESULT(0) }
        WM_SETCURSOR if l.0 & 0xffff == HTCLIENT as isize => { set_cursor(); LRESULT(1) }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => { let _ = ValidateRect(h, None); DIRTY.set(true); paint_now(); LRESULT(0) }
        WM_SIZE => { DIRTY.set(true); paint_now(); LRESULT(0) }
        WM_TIMER | WM_APP => { DIRTY.set(true); LRESULT(0) }
        WM_GETMINMAXINFO => { let q = &mut *(l.0 as *mut MINMAXINFO); let k = DPI.get() / 96.; q.ptMinTrackSize = POINT { x: (1060. * k) as i32, y: (680. * k) as i32 }; LRESULT(0) }
        WM_DPICHANGED => { DPI.set((w.0 & 0xffff) as f32); let q = &*(l.0 as *const RECT); let _ = SetWindowPos(h, None, q.left, q.top, q.right - q.left, q.bottom - q.top, SWP_NOZORDER | SWP_NOACTIVATE); DIRTY.set(true); LRESULT(0) }
        WM_QUERYENDSESSION => { let p = HOST.get(); if !p.is_null() && !BUSY.get() { (*p).app.save() } LRESULT(1) }
        WM_DESTROY => { PostQuitMessage(0); LRESULT(0) }
        _ => DefWindowProcW(h, m, w, l),
    }
} }
fn err(s: &str) { unsafe { MessageBoxW(None, &HSTRING::from(s), w!("פיקסאלבום"), MB_OK | MB_ICONERROR | MB_RTLREADING | MB_RIGHT); } }
pub fn run(args: Vec<String>) { if let Err(e) = go(args) { err(&format!("התוכנה לא הצליחה להיפתח.\n{}", e.message())) } }
fn go(args: Vec<String>) -> Result<()> { unsafe {
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); let _ = OleInitialize(None); if !assets().join("fonts").is_dir() { err("תיקיית assets חסרה. יש לחלץ את כל התיקייה מקובץ ה־ZIP ולהפעיל את PixAlbum.exe מתוכה."); return Ok(()); }
    let hi = GetModuleHandleW(None)?; let ic = LoadIconW(hi, PCWSTR(1 as _)).unwrap_or_default(); let cls = w!("PixAlbumWindow"); RegisterClassExW(&WNDCLASSEXW { cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: hi.into(), hIcon: ic, hIconSm: ic, lpszClassName: cls, ..Default::default() });
    let k = GetDpiForSystem().max(96) as f32 / 96.; DPI.set(k * 96.); let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)); let (w, h) = (((1400. * k) as i32).min(sw * 95 / 100), ((880. * k) as i32).min(sh * 92 / 100));
    let hw = CreateWindowExW(WS_EX_ACCEPTFILES, cls, w!("פיקסאלבום"), WS_OVERLAPPEDWINDOW, (sw - w) / 2, (sh - h) / 2 - (10. * k) as i32, w, h, None, None, hi, None)?; let d = GetDpiForWindow(hw); if d > 0 { DPI.set(d as f32) }
    for (a, v) in [(DWMWA_CAPTION_COLOR, 0x5c2733u32), (DWMWA_TEXT_COLOR, 0xffffff), (DWMWA_USE_IMMERSIVE_DARK_MODE, 1)] { let _ = DwmSetWindowAttribute(hw, a, &v as *const _ as _, 4); }
    let f = d2d()?; let hrt = mk_rt(&f, hw, DPI.get())?; let (dl, ds) = load_decor(); let g = Gfx::new(f.clone(), hrt.cast()?, &assets(), ds.clone())?; let mut ui = Ui::new(g); ui.clipboard = Some(clipboard); HW.store(hw.0 as isize, std::sync::atomic::Ordering::Relaxed); let app = App::new(ui, dl, ds, DPI.get() / 96.);
    let host = Box::into_raw(Box::new(Host { app, hrt, f, last: std::time::Instant::now(), live: true })); HOST.set(host); if !args.is_empty() { INP.with(|i| i.borrow_mut().drops = args) } let _ = ShowWindow(hw, if sw as f32 / k < 1480. { SW_SHOWMAXIMIZED } else { SW_SHOW }); SetTimer(hw, 1, 400, None);
    let mut m = MSG::default();
    'o: loop {
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { if m.message == WM_QUIT { break 'o; } if m.message == WM_TIMER && !DIRTY.get() && !(*host).app.needs_tick() { continue; } let _ = TranslateMessage(&m); DispatchMessageW(&m); }
        if DIRTY.get() || (*host).live { let t = std::time::Instant::now(); paint_now(); let e = t.elapsed().as_millis() as u32; if (*host).live && e < 6 { std::thread::sleep(std::time::Duration::from_millis(8)) } } else { let _ = WaitMessage(); }
        if !(*host).app.acts.is_empty() { BUSY.set(true); (*host).app.run_acts(); BUSY.set(false); DIRTY.set(true) }
    }
    BUSY.set(true); (*host).app.shutdown(); std::process::exit(0)
} }

// ---------------------------------------------------------------- shell helpers
/// kind: 0 folders, 1 pictures, 2 save as PDF (the title is the suggested name), 3 AI model. Must run on its own thread.
pub fn pick(kind: u8, title: &str) -> Option<Vec<PathBuf>> { unsafe { let h = hwnd();
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); if kind == 2 { return save(h, title).map(|p| vec![p]); }
    let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?; let o = d.GetOptions().ok()?; d.SetOptions(o | FOS_FORCEFILESYSTEM | FOS_ALLOWMULTISELECT | if kind == 0 || kind == 4 { FOS_PICKFOLDERS } else { FOS_FILEMUSTEXIST }).ok()?; let _ = d.SetTitle(&HSTRING::from(title));
    if kind == 1 { let _ = d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("תמונות"), pszSpec: w!("*.jpg;*.jpeg;*.png;*.webp;*.heic;*.heif;*.tif;*.tiff;*.bmp;*.gif") }]); } if kind == 3 { let _ = d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("מודל AI (GGUF)"), pszSpec: w!("*.gguf") }]); } d.Show(h).ok()?; let r = d.GetResults().ok()?; let mut v = vec![]; for i in 0..r.GetCount().ok()? { if let Ok(p) = r.GetItemAt(i).and_then(|x| x.GetDisplayName(SIGDN_FILESYSPATH)) { v.push(PathBuf::from(p.to_string().unwrap_or_default())); CoTaskMemFree(Some(p.0 as _)) } } if v.is_empty() { None } else { Some(v) }
} }
fn save(h: HWND, name: &str) -> Option<PathBuf> { unsafe {
    let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?; let _ = d.SetTitle(w!("שמירת האלבום")); let _ = d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("PDF"), pszSpec: w!("*.pdf") }]); let _ = d.SetDefaultExtension(w!("pdf")); let _ = d.SetFileName(&HSTRING::from(name)); d.Show(h).ok()?; let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?; let s = p.to_string().ok()?; CoTaskMemFree(Some(p.0 as _)); Some(s.into())
} }
pub fn open(u: &str) { unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(u), None, None, SW_SHOWNORMAL); } }
/// Opens the folder that contains the file and highlights it.
pub fn reveal(p: &Path) { unsafe { if p.is_dir() { open(&p.to_string_lossy()); return; } ShellExecuteW(None, w!("open"), w!("explorer.exe"), &HSTRING::from(format!("/select,\"{}\"", p.display())), None, SW_SHOWNORMAL); } }
pub fn clipboard(s: Option<&str>) -> Option<String> { unsafe {
    OpenClipboard(None).ok()?; let r = (|| { match s {
        Some(s) => { let _ = EmptyClipboard(); let u: Vec<u16> = s.encode_utf16().chain([0]).collect(); let h = GlobalAlloc(GMEM_MOVEABLE, u.len() * 2).ok()?; let p = GlobalLock(h) as *mut u16; if p.is_null() { return None; } std::ptr::copy_nonoverlapping(u.as_ptr(), p, u.len()); let _ = GlobalUnlock(h); let _ = SetClipboardData(CF_UNICODETEXT.0 as u32, HANDLE(h.0)); None }
        None => { let h = GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?; let g = HGLOBAL(h.0); let p = GlobalLock(g) as *const u16; if p.is_null() { return None; } let max = GlobalSize(g) / 2; let mut n = 0; while n < max && *p.add(n) != 0 { n += 1 } let t = String::from_utf16_lossy(std::slice::from_raw_parts(p, n)); let _ = GlobalUnlock(g); Some(t) } } })(); let _ = CloseClipboard(); r
} }
