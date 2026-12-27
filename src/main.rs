#![windows_subsystem = "windows"]
#![allow(clippy::too_many_arguments)]
use pxnn::{img, texture};
mod album; mod face; mod json; mod layout; mod model; mod pdf; mod plan; mod svg; mod themes;
#[cfg(windows)] mod app; #[cfg(windows)] mod engine; #[cfg(windows)] mod gfx; #[cfg(windows)] mod load; #[cfg(windows)] mod scr_create; #[cfg(windows)] mod scr_editor; #[cfg(windows)] mod scr_people; #[cfg(windows)] mod scr_photos; #[cfg(windows)] mod ui; #[cfg(windows)] mod win;
#[cfg(windows)]
fn main() { let a: Vec<String> = std::env::args().skip(1).collect(); if a.first().is_some_and(|x| x == "--auto") { use std::io::Write; let r = engine::auto(&a[1..]); let _ = match &r { Ok(s) => writeln!(std::io::stdout(), "OK {s}"), Err(e) => writeln!(std::io::stdout(), "ERROR {e}") }; std::process::exit(r.is_err() as i32) } win::run(a) }
#[cfg(not(windows))]
fn main() { eprintln!("PixAlbum runs on Windows only") }
