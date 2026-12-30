//! macOS, Linux and Android: SDL for the window, tiny-skia for print, and small system helpers.
pub mod gfx; pub mod load; pub mod sys; pub mod text; pub mod win;
#[cfg(target_os = "android")] pub mod droid;
/// Is this a phone or a tablet?
pub const PHONE: bool = cfg!(target_os = "android");
