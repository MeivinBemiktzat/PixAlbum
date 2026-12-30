#![windows_subsystem = "windows"]
#![allow(clippy::too_many_arguments)]
use pxnn::{img, texture};
mod album; mod app; mod engine; mod face; mod gfx; mod gguf; mod json; mod layout; mod load; mod local; mod model; mod pdf; mod plan; mod scr_create; mod scr_editor; mod scr_local; mod scr_people; mod scr_photos; mod svg; mod themes; mod ui;
#[cfg(windows)] #[path = "win/mod.rs"] mod os;
#[cfg(not(windows))] #[path = "px/mod.rs"] mod os;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().is_some_and(|x| x == "--auto" || x == "--ask") { use std::io::Write; let r = if a[0] == "--ask" { scr_local::ask(&a[1..]) } else { engine::auto(&a[1..]) }; let _ = match &r { Ok(s) => writeln!(std::io::stdout(), "OK {s}"), Err(e) => writeln!(std::io::stdout(), "ERROR {e}") }; std::process::exit(r.is_err() as i32) }
    os::win::run(a)
}
