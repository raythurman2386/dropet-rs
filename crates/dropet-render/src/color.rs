//! Color math for packed `0xRRGGBB` colors.

pub use dropet_core::fx::{clamp01, lerp_f, smooth};

/// Background shown by terminal letterboxing (matches the scene's darkest ink).
pub const LETTERBOX: u32 = 0x0b0710;

pub fn rgb(r: u32, g: u32, b: u32) -> u32 {
    ((r & 255) << 16) | ((g & 255) << 8) | (b & 255)
}

pub fn col_r(c: u32) -> u32 {
    (c >> 16) & 255
}

pub fn col_g(c: u32) -> u32 {
    (c >> 8) & 255
}

pub fn col_b(c: u32) -> u32 {
    c & 255
}

fn ch_lerp(a: u32, b: u32, t: f64) -> u32 {
    let af = a as f64;
    let bf = b as f64;
    ((af + (bf - af) * t + 0.5) as u32) & 255
}

/// Linear blend between two packed colors; `t` is clamped to 0..1.
pub fn col_lerp(a: u32, b: u32, t: f64) -> u32 {
    let x = clamp01(t);
    rgb(
        ch_lerp(col_r(a), col_r(b), x),
        ch_lerp(col_g(a), col_g(b), x),
        ch_lerp(col_b(a), col_b(b), x),
    )
}

pub fn min255(v: u32) -> u32 {
    if v > 255 {
        255
    } else {
        v
    }
}

pub fn col_mul(c: u32, f: f64) -> u32 {
    let r = (col_r(c) as f64 * f + 0.5) as u32;
    let g = (col_g(c) as f64 * f + 0.5) as u32;
    let b = (col_b(c) as f64 * f + 0.5) as u32;
    rgb(min255(r), min255(g), min255(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_helpers_blend_and_clamp() {
        assert_eq!(rgb(0x12, 0x34, 0x56), 0x123456);
        assert_eq!(col_r(0x123456), 0x12);
        assert_eq!(col_g(0x123456), 0x34);
        assert_eq!(col_b(0x123456), 0x56);
        assert_eq!(col_lerp(0x000000, 0xffffff, 0.5), 0x808080);
        assert_eq!(col_lerp(0x102030, 0xffffff, 2.0), 0xffffff);
        assert_eq!(clamp01(-1.0), 0.0);
        assert_eq!(clamp01(2.0), 1.0);
        assert_eq!(clamp01(0.25), 0.25);
        assert_eq!(col_mul(0x102030, 2.0), 0x204060);
    }
}
