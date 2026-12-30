//! macOS, Linux and Android: SDL for the window, tiny-skia for print, and small system helpers.
pub mod gfx; pub mod load; pub mod sys; pub mod text; pub mod win;
#[cfg(target_os = "android")] pub mod droid;
/// Is this a phone or a tablet?
pub fn phone() -> bool { cfg!(target_os = "android") || TEST.get_or_init(|| std::env::var("PIXALBUM_PHONE").ok()).is_some() }
/// `PIXALBUM_PHONE=400x800` shows the phone layout in a window of that size, for testing.
pub static TEST: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
#[cfg(target_os = "android")] pub use droid as hooks;
/// Hooks that only Android needs.
#[cfg(not(target_os = "android"))]
pub mod hooks {
    use std::path::{Path, PathBuf};
    pub fn refresh(_: &Path) {} pub fn tidy() {} pub fn drop_model(_: &str) {}
    pub fn deliver(r: Result<PathBuf, String>, _: &Path) -> Result<PathBuf, String> { r }
}
