//! Window, touch gestures, dialogs and clipboard through SDL.
use super::gfx::Out;
use crate::app::App;
use crate::engine::*;
use crate::gfx::*;
use crate::ui::*;
use sdl3_sys::everything::*;
use std::ffi::{c_void, CStr, CString};
#[cfg(not(target_os = "android"))] use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering::*};
#[cfg(not(target_os = "android"))] use std::sync::mpsc::{channel, Sender};
use std::time::Instant;

static WAKE: AtomicU32 = AtomicU32::new(0);
static WIN: AtomicPtr<SDL_Window> = AtomicPtr::new(std::ptr::null_mut());
static ALIVE: AtomicBool = AtomicBool::new(false);
static APP: AtomicPtr<App> = AtomicPtr::new(std::ptr::null_mut());
static BUSY: AtomicBool = AtomicBool::new(false);
/// Does the graphics context still exist?
pub fn alive() -> bool { ALIVE.load(Relaxed) }
/// Makes the window draw again; called from background threads.
pub fn wake() { let k = WAKE.load(Relaxed); if k != 0 { unsafe { let mut e = SDL_Event::default(); e.r#type = k; SDL_PushEvent(&mut e); } } }
fn cs(s: &str) -> CString { CString::new(s.replace('\0', "")).unwrap_or_default() }
fn sdl_err() -> String { unsafe { CStr::from_ptr(SDL_GetError()).to_string_lossy().into_owned() } }
fn err(s: &str) { eprintln!("{s}"); unsafe { SDL_ShowSimpleMessageBox(SDL_MESSAGEBOX_ERROR, cs("פיקסאלבום").as_ptr(), cs(s).as_ptr(), std::ptr::null_mut()); } }
pub fn run(args: Vec<String>) { if let Err(e) = go(args) { err(&format!("התוכנה לא הצליחה להיפתח.\n{e}")) } }

/// Android stops the program soon after it leaves the screen, so work is saved at once.
unsafe extern "C" fn watch(_: *mut c_void, e: *mut SDL_Event) -> bool { let t = SDL_EventType((*e).r#type); if t == SDL_EVENT_WILL_ENTER_BACKGROUND || t == SDL_EVENT_TERMINATING { let p = APP.load(Relaxed); if !p.is_null() && !BUSY.load(Relaxed) { (*p).app_save() } } true }
/// The virtual key codes of Windows, which the interface uses everywhere.
fn vk(k: &SDL_KeyboardEvent) -> u16 {
    match k.scancode { SDL_SCANCODE_LEFT => 0x25, SDL_SCANCODE_UP => 0x26, SDL_SCANCODE_RIGHT => 0x27, SDL_SCANCODE_DOWN => 0x28, SDL_SCANCODE_HOME => 0x24, SDL_SCANCODE_END => 0x23, SDL_SCANCODE_PAGEUP => 0x21, SDL_SCANCODE_PAGEDOWN => 0x22, SDL_SCANCODE_BACKSPACE => 8, SDL_SCANCODE_DELETE => 0x2e, SDL_SCANCODE_RETURN | SDL_SCANCODE_KP_ENTER => 0x0d, SDL_SCANCODE_ESCAPE => 0x1b, SDL_SCANCODE_TAB => 9, SDL_SCANCODE_SPACE => 0x20,
        // shortcuts follow the key itself, so they work with a Hebrew keyboard as well
        s => { let c = k.key.0; if (0x61..=0x7a).contains(&c) { c as u16 - 0x20 } else if (SDL_SCANCODE_A.0..=SDL_SCANCODE_Z.0).contains(&s.0) { (s.0 - SDL_SCANCODE_A.0) as u16 + 0x41 } else { 0 } } } }
struct Touch { id: u64, x0: f32, y0: f32, t: Instant, moved: bool, long: bool }

fn go(args: Vec<String>) -> Result<(), String> { unsafe {
    let start = Instant::now(); SDL_SetAppMetadata(c"PixAlbum".as_ptr(), cs(env!("CARGO_PKG_VERSION")).as_ptr(), c"io.github.meivinbemiktzat.pixalbum".as_ptr());
    for (k, v) in [(c"SDL_TOUCH_MOUSE_EVENTS", c"0"), (c"SDL_MOUSE_TOUCH_EVENTS", c"0"), (c"SDL_ANDROID_TRAP_BACK_BUTTON", c"1"), (c"SDL_VIDEO_ALLOW_SCREENSAVER", c"1"), (c"SDL_ENABLE_SCREEN_KEYBOARD", c"auto"), (c"SDL_MAC_SCROLL_MOMENTUM", c"1"), (c"SDL_MOUSE_FOCUS_CLICKTHROUGH", c"1")] { SDL_SetHint(k.as_ptr(), v.as_ptr()); }
    if !SDL_Init(SDL_INIT_VIDEO) { return Err(sdl_err()); } #[cfg(target_os = "android")] super::droid::prepare()?;
    if !assets().join("fonts").is_dir() { return Err("תיקיית assets חסרה. התקינו את פיקסאלבום מחדש.".into()); }
    let mut us = SDL_Rect::default(); let dsp = SDL_GetPrimaryDisplay(); SDL_GetDisplayUsableBounds(dsp, &mut us); let ds = SDL_GetDisplayContentScale(dsp).max(0.5); let big = us.w as f32 / ds < 1480.;
    let dens = if cfg!(target_os = "macos") { 1. } else { ds }; let (w, h) = (((1400. * dens) as i32).min((us.w * 95 / 100).max(400)), ((880. * dens) as i32).min((us.h * 92 / 100).max(300)));
    super::phone(); let test = super::TEST.get().and_then(|t| t.as_ref()).and_then(|t| t.split_once('x')).and_then(|t| Some((t.0.parse().ok()?, t.1.parse().ok()?))); let (w, h) = test.unwrap_or((w, h)); let mice = test.is_none(); if !mice { SDL_SetHint(c"SDL_MOUSE_TOUCH_EVENTS".as_ptr(), c"1".as_ptr()); }
    let win = SDL_CreateWindow(cs("פיקסאלבום").as_ptr(), w, h, SDL_WINDOW_RESIZABLE | SDL_WINDOW_HIGH_PIXEL_DENSITY | SDL_WINDOW_HIDDEN); if win.is_null() { return Err(sdl_err()); } WIN.store(win, Relaxed);
    let rn = SDL_CreateRenderer(win, std::ptr::null()); if rn.is_null() { return Err(sdl_err()); } SDL_SetRenderVSync(rn, 1); SDL_SetRenderDrawBlendMode(rn, SDL_BLENDMODE_BLEND); ALIVE.store(true, Relaxed);
    let max = SDL_GetNumberProperty(SDL_GetRendererProperties(rn), SDL_PROP_RENDERER_MAX_TEXTURE_SIZE_NUMBER, 4096).clamp(2048, 16384) as i32; WAKE.store(SDL_RegisterEvents(1), Relaxed);
    if cfg!(target_os = "linux") { if let Ok(p) = crate::load::decode(&assets().join("icon.png"), 1, 256) { let mut d = p.d; let s = SDL_CreateSurfaceFrom(p.w as i32, p.h as i32, SDL_PIXELFORMAT_ARGB8888, d.as_mut_ptr() as _, p.w as i32 * 4); if !s.is_null() { SDL_SetWindowIcon(win, s); SDL_DestroySurface(s); } } }
    if !crate::os::phone() { SDL_SetWindowMinimumSize(win, (1060. * dens) as i32, (680. * dens) as i32); if big { SDL_MaximizeWindow(win); } } SDL_ShowWindow(win); SDL_StopTextInput(win);
    let (dl, dsrc) = load_decor(); let g = Gfx::new(Out::Screen(rn, max), &assets(), dsrc.clone()); let mut ui = Ui::new(g); ui.clipboard = Some(clipboard); let app = Box::into_raw(Box::new(App::new(ui, dl, dsrc, 1.))); APP.store(app, Relaxed); SDL_AddEventWatch(Some(watch), std::ptr::null_mut()); let app = &mut *app;
    let mut i = Input { drops: args, x: -1e4, y: -1e4, ..Default::default() }; let (mut dirty, mut live, mut last, mut quit, mut typing) = (true, true, Instant::now(), false, false); let mut fresh = Instant::now(); // when the window last changed: its new surface may miss the first picture
    let cur: Vec<*mut SDL_Cursor> = [SDL_SYSTEM_CURSOR_DEFAULT, SDL_SYSTEM_CURSOR_POINTER, SDL_SYSTEM_CURSOR_TEXT, SDL_SYSTEM_CURSOR_MOVE, SDL_SYSTEM_CURSOR_NWSE_RESIZE, SDL_SYSTEM_CURSOR_NESW_RESIZE, SDL_SYSTEM_CURSOR_EW_RESIZE, SDL_SYSTEM_CURSOR_NS_RESIZE].into_iter().map(|c| SDL_CreateSystemCursor(c)).collect(); let mut shown = 0u8;
    let mut fingers: Vec<(u64, f32, f32)> = vec![]; let mut tch: Option<Touch> = None; let mut tap = (Instant::now(), -1e4f32, -1e4f32); let mut awake = false; let mut leave = false; let mut view = View::default(); let _ = start;
    while !quit {
        let hold = tch.as_ref().is_some_and(|t| !t.moved && !t.long); let mut e = SDL_Event::default(); let mut any = if dirty || live || leave { SDL_PollEvent(&mut e) } else { SDL_WaitEventTimeout(&mut e, if hold { 60 } else { 400 }) }; if !any && app.needs_tick() { dirty = true }
        while any {
            let t = SDL_EventType(e.r#type); if t == SDL_EVENT_DID_ENTER_FOREGROUND || (t.0 >= SDL_EVENT_WINDOW_FIRST.0 && t.0 <= SDL_EVENT_WINDOW_LAST.0) { fresh = Instant::now() } let md = SDL_GetModState(); let (c, s) = (md & (SDL_KMOD_CTRL | SDL_KMOD_GUI) != 0, md & SDL_KMOD_SHIFT != 0); let pd = SDL_GetWindowPixelDensity(win).max(0.1); let pt = |x: f32, y: f32| ((x * pd - view.x) / view.k, (y * pd - view.y) / view.k); let mut stop = false; dirty = true;
            match t {
                SDL_EVENT_QUIT | SDL_EVENT_WINDOW_CLOSE_REQUESTED | SDL_EVENT_TERMINATING => quit = true,
                SDL_EVENT_MOUSE_MOTION | SDL_EVENT_MOUSE_BUTTON_DOWN | SDL_EVENT_MOUSE_BUTTON_UP | SDL_EVENT_WINDOW_MOUSE_LEAVE if !mice => {}
                SDL_EVENT_MOUSE_MOTION => { (i.x, i.y) = pt(e.motion.x, e.motion.y); i.touch = false; i.ctrl = c; i.shift = s }
                SDL_EVENT_WINDOW_MOUSE_LEAVE => if !i.down { i.x = -1e4; i.y = -1e4 },
                SDL_EVENT_MOUSE_BUTTON_DOWN if e.button.button == 1 => { (i.x, i.y) = pt(e.button.x, e.button.y); i.touch = false; i.down = true; i.press = true; i.dbl = e.button.clicks == 2; i.ctrl = c; i.shift = s; SDL_CaptureMouse(true); stop = true }
                SDL_EVENT_MOUSE_BUTTON_UP if e.button.button == 1 => { (i.x, i.y) = pt(e.button.x, e.button.y); i.down = false; i.release = true; SDL_CaptureMouse(false); stop = true }
                SDL_EVENT_MOUSE_BUTTON_DOWN if e.button.button == 3 => { (i.x, i.y) = pt(e.button.x, e.button.y); i.rpress = true; stop = true }
                SDL_EVENT_MOUSE_WHEEL => { i.wheel += e.wheel.y * if e.wheel.direction == SDL_MOUSEWHEEL_FLIPPED && !cfg!(target_os = "macos") { -1. } else { 1. }; i.ctrl = c; i.shift = s }
                SDL_EVENT_PINCH_UPDATE => { i.wheel += e.pinch.scale.max(0.1).ln() / 1.12f32.ln(); i.ctrl = true }
                SDL_EVENT_KEY_DOWN => { i.ctrl = c; i.shift = s; i.alt = md & SDL_KMOD_ALT != 0; if e.key.scancode == SDL_SCANCODE_AC_BACK { if i.keys.is_empty() { i.keys.push((0x1b, false, false)); i.back = true } } else { let k = vk(&e.key); if k != 0 { i.keys.push((k, c, s)) } } }
                SDL_EVENT_KEY_UP => { i.ctrl = c; i.shift = s; i.alt = md & SDL_KMOD_ALT != 0 }
                SDL_EVENT_TEXT_INPUT => { let t = CStr::from_ptr(e.text.text).to_string_lossy(); i.chars.extend(t.encode_utf16().map(|c| if c == 13 { 10 } else { c })) }
                SDL_EVENT_DROP_FILE => { if !e.drop.data.is_null() { i.drops.push(CStr::from_ptr(e.drop.data).to_string_lossy().into_owned()) } }
                SDL_EVENT_FINGER_DOWN => { let (x, y) = pt(e.tfinger.x * view.sw / pd, e.tfinger.y * view.sh / pd); fingers.push((e.tfinger.fingerID.0, x, y)); i.touch = true; if fingers.len() == 1 { i.x = x; i.y = y; i.down = true; i.press = true; i.ctrl = false; i.shift = false; i.dbl = tap.0.elapsed().as_millis() < 320 && (tap.1 - x).hypot(tap.2 - y) < 24.; tap = (Instant::now(), x, y); tch = Some(Touch { id: e.tfinger.fingerID.0, x0: x, y0: y, t: Instant::now(), moved: false, long: false }) } else { tch = None; if i.down { i.down = false; i.cancel = true } } stop = true }
                SDL_EVENT_FINGER_MOTION => { let (x, y) = pt(e.tfinger.x * view.sw / pd, e.tfinger.y * view.sh / pd); if fingers.len() >= 2 { let (a, b) = (fingers[0], fingers[1]); if let Some(f) = fingers.iter_mut().find(|f| f.0 == e.tfinger.fingerID.0) { f.1 = x; f.2 = y } let (c, d) = (fingers[0], fingers[1]); let k = (c.1 - d.1).hypot(c.2 - d.2).max(1.) / (a.1 - b.1).hypot(a.2 - b.2).max(1.); i.wheel += k.ln() / 1.12f32.ln(); i.ctrl = true; i.pan.0 += (c.1 + d.1 - a.1 - b.1) / 2.; i.pan.1 += (c.2 + d.2 - a.2 - b.2) / 2.; i.x = (c.1 + d.1) / 2.; i.y = (c.2 + d.2) / 2. }
                    else { if let Some(f) = fingers.iter_mut().find(|f| f.0 == e.tfinger.fingerID.0) { f.1 = x; f.2 = y } if let Some(t) = tch.as_mut().filter(|t| t.id == e.tfinger.fingerID.0) { if (x - t.x0).hypot(y - t.y0) > 9. { t.moved = true } i.x = x; i.y = y } } }
                SDL_EVENT_FINGER_UP | SDL_EVENT_FINGER_CANCELED => { fingers.retain(|f| f.0 != e.tfinger.fingerID.0); if tch.as_ref().is_some_and(|t| t.id == e.tfinger.fingerID.0) { tch = None; i.down = false; if t == SDL_EVENT_FINGER_UP { i.release = true } else { i.cancel = true } } if fingers.is_empty() { i.ctrl = false; leave = true } stop = true }
                SDL_EVENT_RENDER_DEVICE_RESET | SDL_EVENT_RENDER_TARGETS_RESET => { app.cache.clear(); app.ui.g.lost() }
                SDL_EVENT_SCREEN_KEYBOARD_HIDDEN => if cfg!(target_os = "android") { app.ui.focus = 0 },
                _ => {}
            }
            // a press and its release must reach the interface in separate frames
            if stop || quit { break; } any = SDL_PollEvent(&mut e);
        }
        #[cfg(target_os = "android")] i.drops.extend(super::droid::drops());
        let busy = app.working(); if busy != awake { awake = busy; if busy { SDL_DisableScreenSaver(); } else { SDL_EnableScreenSaver(); } }
        if let Some(t) = &mut tch { if !t.moved && !t.long && t.t.elapsed().as_millis() > 430 { t.long = true; i.long = true; i.rpress = true; dirty = true } }
        if dirty || live || leave {
            BUSY.store(true, Relaxed); dirty = false; let gone = leave && !i.release && !i.cancel; if gone { leave = false; if !i.down { i.x = -1e4; i.y = -1e4 } } let (mut pw, mut ph) = (0, 0); SDL_GetRenderOutputSize(rn, &mut pw, &mut ph); view = View::of(win, pw.max(8) as f32, ph.max(8) as f32);
            let dt = if live { last.elapsed().as_secs_f32() } else { 0.016 }; last = Instant::now(); app.scale = view.k; app.ui.i = i.clone(); i.clear(); app.ui.kb = view.kb; let p = app.ui.p.side0; SDL_SetRenderClipRect(rn, std::ptr::null()); SDL_SetRenderDrawColor(rn, (p >> 16) as u8, (p >> 8) as u8, p as u8, 255); SDL_RenderClear(rn);
            app.ui.g.next(); app.ui.g.set(sct(view.k, view.k, view.x, view.y)); live = app.frame(view.w, view.h, dt); live |= cfg!(target_os = "android") && fresh.elapsed().as_millis() < 2000; SDL_RenderPresent(rn); if app.ui.leave { app.ui.leave = false; app.app_save(); SDL_MinimizeWindow(win); }
            let c = app.ui.cursor; if c != shown { shown = c; SDL_SetCursor(cur[c as usize % cur.len()]); } let f = app.ui.focus != 0; if f != typing { typing = f; if f { let p = SDL_CreateProperties(); SDL_SetNumberProperty(p, SDL_PROP_TEXTINPUT_TYPE_NUMBER, if app.ui.secret { SDL_TEXTINPUT_TYPE_TEXT_PASSWORD_VISIBLE.0 as i64 } else { SDL_TEXTINPUT_TYPE_TEXT.0 as i64 }); SDL_SetNumberProperty(p, SDL_PROP_TEXTINPUT_CAPITALIZATION_NUMBER, SDL_CAPITALIZE_NONE.0 as i64); SDL_StartTextInputWithProperties(win, p); SDL_DestroyProperties(p); } else { SDL_StopTextInput(win); } }
            if !app.acts.is_empty() { app.run_acts(); dirty = true } BUSY.store(false, Relaxed); if live && last.elapsed().as_millis() < 5 { SDL_Delay(6) }
        }
    }
    BUSY.store(true, Relaxed); app.shutdown(); crate::local::stop(); ALIVE.store(false, Relaxed); SDL_DestroyRenderer(rn); SDL_DestroyWindow(win); SDL_Quit(); std::process::exit(0)
} }

/// Where the interface sits on the screen: `k` pixels per unit, offset by the system bars.
#[derive(Default, Clone, Copy)]
struct View { k: f32, x: f32, y: f32, w: f32, h: f32, sw: f32, sh: f32, kb: bool }
impl View { fn of(win: *mut SDL_Window, sw: f32, sh: f32) -> View {
    let d = unsafe { SDL_GetWindowDisplayScale(win) }.max(0.5); #[cfg(target_os = "android")] let (l, t, r, b, kb) = super::droid::insets(); #[cfg(not(target_os = "android"))] let (l, t, r, b, kb): (f32, f32, f32, f32, f32) = (0., 0., 0., 0., 0.);
    let (pw, ph) = ((sw - l - r).max(8.), (sh - t - b.max(kb)).max(8.)); let full = (sh - t - b).max(8.);
    // phones held upright get the narrow layout; everything else needs the full desktop area
    let k = if crate::os::phone() { if pw < full * 1.05 { d.min(pw / 400.).max(pw / 760.) } else { d.min(pw / 1060.).min(full / 600.) } } else { d.min(pw / 760.).min(ph / 560.) }.max(0.3); View { k, x: l, y: t, w: pw / k, h: ph / k, sw, sh, kb: kb > 0. } } }

// ---------------------------------------------------------------- system dialogs
#[cfg(not(target_os = "android"))]
mod dlg {
    use super::*;
    struct Ask { tx: Sender<Option<Vec<PathBuf>>>, kind: u8, title: CString, name: CString, filters: Vec<SDL_DialogFileFilter>, _keep: Vec<CString> }
    unsafe extern "C" fn done(u: *mut c_void, l: *const *const std::ffi::c_char, _: i32) { let a = Box::from_raw(u as *mut Ask); let mut v = vec![]; if !l.is_null() { let mut k = 0; while !(*l.add(k)).is_null() { v.push(PathBuf::from(CStr::from_ptr(*l.add(k)).to_string_lossy().into_owned())); k += 1 } } let _ = a.tx.send(if v.is_empty() { None } else { Some(v) }); }
    unsafe extern "C" fn show(u: *mut c_void) { let a = &*(u as *mut Ask); let p = SDL_CreateProperties(); SDL_SetPointerProperty(p, SDL_PROP_FILE_DIALOG_WINDOW_POINTER, WIN.load(Relaxed) as _); SDL_SetStringProperty(p, SDL_PROP_FILE_DIALOG_TITLE_STRING, a.title.as_ptr()); SDL_SetBooleanProperty(p, SDL_PROP_FILE_DIALOG_MANY_BOOLEAN, a.kind != 2 && a.kind != 4);
        if !a.filters.is_empty() { SDL_SetPointerProperty(p, SDL_PROP_FILE_DIALOG_FILTERS_POINTER, a.filters.as_ptr() as _); SDL_SetNumberProperty(p, SDL_PROP_FILE_DIALOG_NFILTERS_NUMBER, a.filters.len() as i64); } if a.kind == 2 { SDL_SetStringProperty(p, SDL_PROP_FILE_DIALOG_LOCATION_STRING, a.name.as_ptr()); } SDL_ShowFileDialogWithProperties(match a.kind { 0 => SDL_FILEDIALOG_OPENFOLDER, 4 => SDL_FILEDIALOG_OPENFOLDER, 2 => SDL_FILEDIALOG_SAVEFILE, _ => SDL_FILEDIALOG_OPENFILE }, Some(done), u, p); SDL_DestroyProperties(p); }
    pub fn pick(kind: u8, title: &str) -> Option<Vec<PathBuf>> {
        let f: Vec<(&str, &str)> = match kind { 1 => vec![("תמונות", "jpg;jpeg;png;webp;heic;heif;tif;tiff;bmp;gif;JPG;JPEG;PNG;WEBP;HEIC;HEIF;TIF;TIFF;BMP;GIF")], 2 => vec![("PDF", "pdf")], 3 => vec![("מודל AI (GGUF)", "gguf")], _ => vec![] }; let keep: Vec<CString> = f.iter().flat_map(|x| [cs(x.0), cs(x.1)]).collect(); let filters = keep.chunks(2).map(|c| SDL_DialogFileFilter { name: c[0].as_ptr(), pattern: c[1].as_ptr() }).collect();
        let dir = std::env::var("HOME").unwrap_or_default(); let docs = Path::new(&dir).join("Documents"); let base = if docs.is_dir() { docs } else { dir.into() }; let (tx, rx) = channel(); let a = Box::new(Ask { tx, kind, title: cs(if kind == 2 { "שמירת האלבום" } else { title }), name: cs(&base.join(format!("{title}.pdf")).to_string_lossy()), filters, _keep: keep });
        unsafe { SDL_RunOnMainThread(Some(show), Box::into_raw(a) as _, false); } rx.recv().ok().flatten() }
}
/// kind: 0 folders, 1 pictures, 2 save as PDF (the title is the suggested name), 3 AI model. Must run on its own thread.
#[cfg(not(target_os = "android"))]
pub fn pick(kind: u8, title: &str) -> Option<Vec<PathBuf>> { dlg::pick(kind, title) }
#[cfg(not(target_os = "android"))]
pub fn open(u: &str) { unsafe { SDL_OpenURL(cs(u).as_ptr()); } }
/// Opens the folder that contains the file and highlights it where the system can.
#[cfg(not(target_os = "android"))]
pub fn reveal(p: &Path) { use std::process::Command; if cfg!(target_os = "macos") { let mut c = Command::new("open"); if !p.is_dir() { c.arg("-R"); } let _ = c.arg(p).spawn(); return; }
    let d = if p.is_dir() { p } else { p.parent().unwrap_or(p) }; let u = |p: &Path| format!("file://{}", p.to_string_lossy().bytes().map(|b| if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>());
    if !p.is_dir() { let ok = Command::new("dbus-send").args(["--session", "--print-reply", "--dest=org.freedesktop.FileManager1", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1.ShowItems", &format!("array:string:{}", u(p)), "string:"]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success()); if ok { return; } } open(&u(d)) }
#[cfg(target_os = "android")]
pub use super::droid::{open, pick, reveal};
pub fn clipboard(s: Option<&str>) -> Option<String> { unsafe { match s { Some(s) => { SDL_SetClipboardText(cs(s).as_ptr()); None } None => { let p = SDL_GetClipboardText(); if p.is_null() { return None; } let t = CStr::from_ptr(p).to_string_lossy().into_owned(); SDL_free(p as _); if t.is_empty() { None } else { Some(t) } } } } }
