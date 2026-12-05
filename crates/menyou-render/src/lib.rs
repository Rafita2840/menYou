//! Composition visuals for the bars and, later, the launcher (D5).
//!
//! Everything is drawn by DWM through `Windows.UI.Composition`: MenYou builds a small
//! tree of visuals once and changes it only when something changes, so it does no work
//! per frame. Windows-only; empty elsewhere.

#[cfg(windows)]
mod glass;
#[cfg(windows)]
mod paint;

#[cfg(windows)]
pub use glass::{Fill, Renderer, Surface, Tint, accent_color, transparency_enabled};
#[cfg(windows)]
pub use paint::{Align, Color, Painter, Shape};
