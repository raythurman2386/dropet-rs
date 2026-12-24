//! A hand-drawn 3x5 pixel font (1px tracking, 4px advance) for HUD and toast text.

use crate::canvas::{can_px, Canvas};

pub const FONT_H: i64 = 5;
pub const FONT_ADV: i64 = 4;

/// 15 bits: five rows of three bits, top row first, MSB = left.
pub fn font_glyph(ch: u8) -> u16 {
    let c = if ch.is_ascii_lowercase() { ch - 32 } else { ch };
    match c {
        b'A' => 0b010_101_111_101_101,
        b'B' => 0b110_101_110_101_110,
        b'C' => 0b011_100_100_100_011,
        b'D' => 0b110_101_101_101_110,
        b'E' => 0b111_100_110_100_111,
        b'F' => 0b111_100_110_100_100,
        b'G' => 0b011_100_101_101_011,
        b'H' => 0b101_101_111_101_101,
        b'I' => 0b111_010_010_010_111,
        b'J' => 0b001_001_001_101_010,
        b'K' => 0b101_101_110_101_101,
        b'L' => 0b100_100_100_100_111,
        b'M' => 0b101_111_111_101_101,
        b'N' => 0b110_101_101_101_101,
        b'O' => 0b010_101_101_101_010,
        b'P' => 0b110_101_110_100_100,
        b'Q' => 0b010_101_101_111_011,
        b'R' => 0b110_101_110_101_101,
        b'S' => 0b011_100_010_001_110,
        b'T' => 0b111_010_010_010_010,
        b'U' => 0b101_101_101_101_111,
        b'V' => 0b101_101_101_101_010,
        b'W' => 0b101_101_111_111_101,
        b'X' => 0b101_101_010_101_101,
        b'Y' => 0b101_101_010_010_010,
        b'Z' => 0b111_001_010_100_111,
        b'0' => 0b111_101_101_101_111,
        b'1' => 0b010_110_010_010_111,
        b'2' => 0b111_001_111_100_111,
        b'3' => 0b111_001_011_001_111,
        b'4' => 0b101_101_111_001_001,
        b'5' => 0b111_100_111_001_111,
        b'6' => 0b111_100_111_101_111,
        b'7' => 0b111_001_001_001_001,
        b'8' => 0b111_101_111_101_111,
        b'9' => 0b111_101_111_001_111,
        b'!' => 0b010_010_010_000_010,
        b'.' => 0b000_000_000_000_010,
        b',' => 0b000_000_000_010_100,
        b'-' => 0b000_000_111_000_000,
        b'_' => 0b000_000_000_000_111,
        b':' => 0b000_010_000_010_000,
        b'/' => 0b001_001_010_100_100,
        b'\\' => 0b100_100_010_001_001,
        b'%' => 0b101_001_010_100_101,
        b'(' => 0b010_100_100_100_010,
        b')' => 0b010_001_001_001_010,
        b'+' => 0b000_010_111_010_000,
        b'=' => 0b000_111_000_111_000,
        b'?' => 0b111_001_011_000_010,
        b'*' => 0b000_101_010_101_000,
        b'<' => 0b001_010_100_010_001,
        b'>' => 0b100_010_001_010_100,
        b'\'' => 0b010_010_000_000_000,
        b'"' => 0b101_101_000_000_000,
        b'[' => 0b110_100_100_100_110,
        b']' => 0b011_001_001_001_011,
        b'|' => 0b010_010_010_010_010,
        b'`' => 0b010_101_010_000_000,
        b'~' => 0b000_010_101_010_000,
        b'#' => 0b101_111_101_111_101,
        _ => 0,
    }
}

/// Draws one glyph with its top-left at `(x, y)` scaled by `s` pixels per font pixel.
pub fn font_char(c: &mut Canvas, x: i64, y: i64, s: i64, ch: u8, col: u32) {
    let g = font_glyph(ch);
    if g == 0 {
        return;
    }
    let mut row = 0i64;
    while row < 5 {
        let rowbits = (g >> (12u16 - (row * 3) as u16)) & 7;
        let mut col_i = 0i64;
        while col_i < 3 {
            let bit = (rowbits >> (2 - col_i) as u16) & 1;
            if bit == 1 {
                let mut yy = 0i64;
                while yy < s {
                    let mut xx = 0i64;
                    while xx < s {
                        can_px(c, x + col_i * s + xx, y + row * s + yy, col);
                        xx += 1;
                    }
                    yy += 1;
                }
            }
            col_i += 1;
        }
        row += 1;
    }
}

pub fn font_width(text: &str, s: i64) -> i64 {
    let n = text.len() as i64;
    if n <= 0 {
        0
    } else {
        (n * 4 - 1) * s
    }
}

pub fn font_draw(c: &mut Canvas, x: i64, y: i64, s: i64, text: &str, col: u32) {
    let mut cx = x;
    for &b in text.as_bytes() {
        if b != b' ' {
            font_char(c, cx, y, s, b, col);
        }
        cx += 4 * s;
    }
}

/// Text with a one-pixel drop shadow (for overlays on the scene).
pub fn font_draw_shadow(c: &mut Canvas, x: i64, y: i64, s: i64, text: &str, col: u32, shadow: u32) {
    font_draw(c, x + s, y + s, s, text, shadow);
    font_draw(c, x, y, s, text, col);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::{can_clear, can_get, can_new};

    #[test]
    fn glyphs_widths_and_drawing() {
        assert_eq!(font_glyph(b'A'), 0b010_101_111_101_101);
        assert_eq!(font_glyph(b'a'), font_glyph(b'A'));
        assert_eq!(font_glyph(b' '), 0);
        assert_eq!(font_width("AB", 1), 7);
        assert_eq!(font_width("AB", 2), 14);
        assert_eq!(font_width("", 1), 0);
        let mut c = can_new();
        can_clear(&mut c, 0);
        font_draw(&mut c, 0, 0, 1, "1", 0xffffff);
        assert_eq!(can_get(&c, 1, 0), 0xffffff);
        assert_eq!(can_get(&c, 0, 0), 0);
        assert_eq!(can_get(&c, 0, 4), 0xffffff);
        assert_eq!(can_get(&c, 2, 4), 0xffffff);
        font_draw(&mut c, 4, 0, 1, "I", 0xffffff);
        assert_eq!(can_get(&c, 5, 1), 0xffffff);
    }
}
