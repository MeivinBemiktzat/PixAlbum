//! The Windows side: Direct2D, WIC, WinHTTP and the window itself.
pub mod gfx; pub mod load; pub mod sys; pub mod win;
/// Is this a phone or a tablet?
pub fn phone() -> bool { false }
/// Hooks that only Android needs.
pub mod hooks {
    use std::path::{Path, PathBuf};
    pub fn refresh(_: &Path) {} pub fn tidy() {} pub fn drop_model(_: &str) {}
    pub fn deliver(r: Result<PathBuf, String>, _: &Path) -> Result<PathBuf, String> { r }
}
