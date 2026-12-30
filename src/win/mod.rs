//! The Windows side: Direct2D, WIC, WinHTTP and the window itself.
pub mod gfx; pub mod load; pub mod sys; pub mod win;
/// Is this a phone or a tablet?
pub fn phone() -> bool { false }
