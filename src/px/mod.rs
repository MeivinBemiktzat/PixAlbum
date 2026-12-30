//! macOS, Linux and Android: SDL for the window, tiny-skia for print, and small system helpers.
pub mod gfx; pub mod load; pub mod sys; pub mod text; pub mod win;
#[cfg(target_os = "android")] pub mod droid;
/// Is this a phone or a tablet?
pub fn phone() -> bool { cfg!(target_os = "android") || TEST.get_or_init(|| std::env::var("PIXALBUM_PHONE").ok()).is_some() }
/// `PIXALBUM_PHONE=400x800` shows the phone layout in a window of that size, for testing.
pub static TEST: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
