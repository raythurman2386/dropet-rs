//! `dropet-render`: pure-Rust 120x80 pixel renderer and output encoders.
//!
//! * [`canvas`] — packed 0xRRGGBB pixel canvas and drawing primitives.
//! * [`color`] — color packing/blending helpers.
//! * [`font`] — hand-drawn 3x5 pixel font.
//! * [`palette`] — body palettes for the eleven blood types and adult care forms.
//! * [`art`] — the complete procedural dropet scene renderer.
//! * [`png`] — PNG snapshots (via the pure-Rust `png` crate).
//! * [`term`] — truecolor half-block and Kitty graphics encoders.

pub mod art;
pub mod canvas;
pub mod color;
pub mod font;
pub mod palette;
pub mod png;
pub mod term;

pub use art::{button_hit, button_x, render_frame};
pub use canvas::{can_new, Canvas, H, NPIX, W};
pub use png::{png_encode_canvas, png_encode_canvas_level};
pub use term::{
    half_screen_invalidate, half_screen_new, halfblock_render, kitty_frame, kitty_probe,
    kitty_reply_ok, term_enter, term_grid, term_leave, HalfScreen, TermGrid,
};
