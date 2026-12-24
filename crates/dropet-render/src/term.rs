//! Terminal presentation: truecolor half-block cells with differential updates, and the
//! Kitty graphics protocol (PNG frames, chunked base64).

use dropet_core::blood::fract;
use dropet_core::fx::play_orb_pos;

use crate::canvas::{Canvas, H, W};
use crate::color::{col_b, col_g, col_r, LETTERBOX};
use crate::png::png_encode_canvas_level;

// ---------------------------------------------------------------------------
// half-block fallback renderer
// ---------------------------------------------------------------------------

pub struct TermGrid {
    pub cols: usize,
    pub rows: usize,
    pub top: Vec<u32>,
    pub bottom: Vec<u32>,
}

pub struct HalfScreen {
    pub cols: usize,
    pub rows: usize,
    pub prev_top: Vec<u32>,
    pub prev_bottom: Vec<u32>,
    pub valid: bool,
}

impl Default for HalfScreen {
    fn default() -> Self {
        Self::new()
    }
}

impl HalfScreen {
    pub fn new() -> Self {
        Self {
            cols: 0,
            rows: 0,
            prev_top: Vec::new(),
            prev_bottom: Vec::new(),
            valid: false,
        }
    }
}

pub fn half_screen_new() -> HalfScreen {
    HalfScreen::new()
}

/// Maps the 120x80 canvas onto a character grid (one cell = 1x2 pixels, drawn with U+2580).
pub fn term_grid(c: &Canvas, cols_in: usize, rows_in: usize) -> TermGrid {
    let cols = cols_in.clamp(8, 500);
    let rows = rows_in.clamp(4, 300);
    let n = cols * rows;
    let mut top = vec![LETTERBOX; n];
    let mut bottom = vec![LETTERBOX; n];
    let sw = cols / W;
    let sh = (rows * 2) / H;
    let s = sw.min(sh);
    if s >= 1 {
        let out_w = W * s;
        let out_h = H * s;
        let x_off = (cols - out_w) / 2;
        let y_off = ((rows * 2) - out_h) / 2;
        for row in 0..rows {
            let yt = row * 2;
            let yb = yt + 1;
            for col in 0..cols {
                if col >= x_off && col < x_off + out_w {
                    let sx = (col - x_off) / s;
                    let k = row * cols + col;
                    if yt >= y_off && yt < y_off + out_h {
                        top[k] = c.px[((yt - y_off) / s) * W + sx];
                    }
                    if yb >= y_off && yb < y_off + out_h {
                        bottom[k] = c.px[((yb - y_off) / s) * W + sx];
                    }
                }
            }
        }
    } else {
        // Terminal smaller than the logical canvas: nearest-neighbor fit to the full grid.
        for row in 0..rows {
            let yt = row * 2;
            let yb = yt + 1;
            let syt = ((yt * H) / (rows * 2)).min(63);
            let syb = ((yb * H) / (rows * 2)).min(63);
            for col in 0..cols {
                let sx = (col * W) / cols;
                let k = row * cols + col;
                top[k] = c.px[syt * W + sx];
                bottom[k] = c.px[syb * W + sx];
            }
        }
    }
    TermGrid {
        cols,
        rows,
        top,
        bottom,
    }
}

fn push_fg(out: &mut Vec<u8>, col: u32) {
    out.extend_from_slice(
        format!("\x1b[38;2;{};{};{}m", col_r(col), col_g(col), col_b(col)).as_bytes(),
    );
}

fn push_bg(out: &mut Vec<u8>, col: u32) {
    out.extend_from_slice(
        format!("\x1b[48;2;{};{};{}m", col_r(col), col_g(col), col_b(col)).as_bytes(),
    );
}

const HALFBLOCK_GLYPH: [u8; 3] = [0xe2, 0x96, 0x80];

/// Produces the byte stream that updates the terminal from the previous grid to this one.
/// Returns an empty vector when nothing changed.
pub fn halfblock_render(hs: &mut HalfScreen, g: &TermGrid) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(4096);
    let n = g.cols * g.rows;
    let can_diff = hs.valid && hs.cols == g.cols && hs.rows == g.rows && hs.prev_top.len() == n;

    let changed = if can_diff {
        let mut c = 0usize;
        for i in 0..n {
            if hs.prev_top[i] != g.top[i] || hs.prev_bottom[i] != g.bottom[i] {
                c += 1;
            }
        }
        c
    } else {
        n
    };
    if changed == 0 {
        return out;
    }
    let full = !can_diff || changed * 100 > n * 30;
    let mut cur_fg: u32 = 0xff000000;
    let mut cur_bg: u32 = 0xff000000;
    if full {
        for row in 0..g.rows {
            out.extend_from_slice(format!("\x1b[{};1H", row + 1).as_bytes());
            for col in 0..g.cols {
                let k = row * g.cols + col;
                let t = g.top[k];
                let b = g.bottom[k];
                if t != cur_fg {
                    push_fg(&mut out, t);
                    cur_fg = t;
                }
                if b != cur_bg {
                    push_bg(&mut out, b);
                    cur_bg = b;
                }
                out.extend_from_slice(&HALFBLOCK_GLYPH);
            }
        }
    } else {
        let mut cursor_set = false;
        let mut next_row = 0usize;
        let mut next_col = 0usize;
        for row in 0..g.rows {
            for col in 0..g.cols {
                let k = row * g.cols + col;
                let t = g.top[k];
                let b = g.bottom[k];
                if hs.prev_top[k] != t || hs.prev_bottom[k] != b {
                    if !cursor_set || row != next_row || col != next_col {
                        out.extend_from_slice(format!("\x1b[{};{}H", row + 1, col + 1).as_bytes());
                    }
                    if t != cur_fg {
                        push_fg(&mut out, t);
                        cur_fg = t;
                    }
                    if b != cur_bg {
                        push_bg(&mut out, b);
                        cur_bg = b;
                    }
                    out.extend_from_slice(&HALFBLOCK_GLYPH);
                    cursor_set = true;
                    next_row = row;
                    next_col = col + 1;
                }
            }
        }
    }
    hs.prev_top = g.top.clone();
    hs.prev_bottom = g.bottom.clone();
    hs.cols = g.cols;
    hs.rows = g.rows;
    hs.valid = true;
    out
}

/// Forces the next half-block update to repaint every cell.
pub fn half_screen_invalidate(hs: &mut HalfScreen) {
    hs.valid = false;
}

// ---------------------------------------------------------------------------
// Kitty graphics protocol
// ---------------------------------------------------------------------------

const B64_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_char(v: u32) -> u8 {
    B64_ALPHABET[(v & 63) as usize]
}

/// Standard base64 with '=' padding, appended straight to `out`.
fn push_b64(out: &mut Vec<u8>, data: &[u8]) {
    let n = data.len();
    let mut i = 0;
    while i + 2 < n {
        let a = data[i] as u32;
        let b = data[i + 1] as u32;
        let c = data[i + 2] as u32;
        out.push(b64_char(a >> 2));
        out.push(b64_char((a << 4) | (b >> 4)));
        out.push(b64_char((b << 2) | (c >> 6)));
        out.push(b64_char(c));
        i += 3;
    }
    let rem = n - i;
    if rem == 1 {
        let a = data[i] as u32;
        out.push(b64_char(a >> 2));
        out.push(b64_char(a << 4));
        out.push(b'=');
        out.push(b'=');
    } else if rem == 2 {
        let a = data[i] as u32;
        let b = data[i + 1] as u32;
        out.push(b64_char(a >> 2));
        out.push(b64_char((a << 4) | (b >> 4)));
        out.push(b64_char(b << 2));
        out.push(b'=');
    }
}

/// Builds one complete Kitty graphics transmission (`a=T`, PNG `f=100`, quiet) that replaces
/// image 1 at placement 1, scaled into `cols` x `rows` cells at terminal cell `(row0, col0)`.
pub fn kitty_frame(c: &Canvas, scale: u64, cols: u64, rows: u64, row0: u64, col0: u64) -> Vec<u8> {
    let s = if scale < 1 { 1 } else { scale };
    let w = (W as u64 * s) as u32;
    let h = (H as u64 * s) as u32;
    let png = png_encode_canvas_level(c, s, 4);
    let mut out: Vec<u8> = Vec::with_capacity(png.len() + 256);
    out.extend_from_slice(format!("\x1b[{row0};{col0}H").as_bytes());
    let raw_per = 3072usize;
    let total = png.len();
    let mut off = 0usize;
    let mut first = true;
    while off < total {
        let end = (off + raw_per).min(total);
        let more = if end < total { 1 } else { 0 };
        if first {
            out.extend_from_slice(
                format!("\x1b_Ga=T,f=100,i=1,p=1,q=1,C=1,c={cols},r={rows},s={w},v={h},m={more};")
                    .as_bytes(),
            );
            first = false;
        } else {
            out.extend_from_slice(format!("\x1b_Gm={more};").as_bytes());
        }
        push_b64(&mut out, &png[off..end]);
        out.extend_from_slice(b"\x1b\\");
        off = end;
    }
    out
}

/// The Kitty query used to detect graphics support: a 1x1 RGB transmit-and-display query.
pub fn kitty_probe() -> &'static str {
    "\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\"
}

/// True when the input bytes contain a Kitty graphics reply (e.g. `ESC_Gi=31;OK ESC\`).
pub fn kitty_reply_ok(bytes: &[u8]) -> bool {
    if bytes.len() < 6 {
        return false;
    }
    let mut i = 0;
    while i + 5 < bytes.len() {
        if bytes[i] == 27 && bytes[i + 1] == b'_' && bytes[i + 2] == b'G' {
            let stop = (i + 24).min(bytes.len());
            let mut j = i + 3;
            while j + 2 < stop {
                if bytes[j] == b';' && bytes[j + 1] == b'O' && bytes[j + 2] == b'K' {
                    return true;
                }
                j += 1;
            }
        }
        i += 1;
    }
    false
}

/// Terminal enter/leave sequences.
pub fn term_enter(alt: bool) -> &'static str {
    if alt {
        "\x1b[?1049h\x1b[?25l\x1b[2J\x1b[H"
    } else {
        "\x1b[?25l\x1b[2J\x1b[H"
    }
}

pub fn term_leave(kitty: bool, alt: bool) -> String {
    let mut s = String::from("\x1b[0m");
    if kitty {
        s.push_str("\x1b_Ga=d,d=A\x1b\\");
    }
    if alt {
        s.push_str("\x1b[?1049l");
    }
    s.push_str("\x1b[?25h");
    s
}

// Keep the shared orb/math helpers linked in this crate for downstream hosts.
#[allow(dead_code)]
pub(crate) fn _shared_math_anchor(t: f64, start: f64) -> (f64, f64) {
    let _ = fract(t);
    play_orb_pos(t, start)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::{can_clear, can_new, can_px};

    #[test]
    fn term_grid_integer_scale_centers_and_letterboxes() {
        let mut c = can_new();
        can_clear(&mut c, 0x102030);
        can_px(&mut c, 0, 0, 0xff0000);
        let g = term_grid(&c, 140, 48);
        assert_eq!(g.cols, 140);
        assert_eq!(g.rows, 48);
        assert_eq!(g.top.len(), 140 * 48);
        assert_eq!(g.top[0], LETTERBOX);
        assert_eq!(g.top[4 * 140 + 10], 0xff0000);
        assert_eq!(g.top[4 * 140 + 11], 0x102030);
        assert_eq!(g.top[5 * 140 + 10], 0x102030);
        let g2 = term_grid(&c, 260, 100);
        assert_eq!(g2.top[10 * 260 + 10], 0xff0000);
        assert_eq!(g2.top[10 * 260 + 11], 0xff0000);
        assert_eq!(g2.bottom[10 * 260 + 10], 0xff0000);
        assert_eq!(g2.top[11 * 260 + 10], 0x102030);
    }

    #[test]
    fn halfblock_full_empty_and_sparse_diff() {
        let mut c = can_new();
        can_clear(&mut c, 0x112233);
        let mut hs = half_screen_new();
        let g = term_grid(&c, 20, 20);
        let out = halfblock_render(&mut hs, &g);
        assert!(out.len() > 1000);
        let g_same = term_grid(&c, 20, 20);
        let out2 = halfblock_render(&mut hs, &g_same);
        assert!(out2.is_empty());
        can_px(&mut c, 0, 0, 0xffffff);
        let g3 = term_grid(&c, 20, 20);
        let out3 = halfblock_render(&mut hs, &g3);
        assert!(out3.len() > 10 && out3.len() < 200);
        let text = String::from_utf8_lossy(&out3);
        assert!(text.contains("\x1b[1;1H"));
        assert!(text.contains('\u{2580}'));
    }

    #[test]
    fn kitty_frame_has_query_reply_and_chunked_png() {
        assert!(kitty_probe().contains("a=q"));
        assert!(kitty_reply_ok(b"\x1b_Gi=31;OK\x1b\\"));
        assert!(!kitty_reply_ok(b"\x1b[?1;2c"));
        let mut c = can_new();
        can_clear(&mut c, 0x334455);
        let frame = kitty_frame(&c, 1, 24, 16, 2, 3);
        let text = String::from_utf8_lossy(&frame);
        assert!(
            text.starts_with("\x1b[2;3H\x1b_Ga=T,f=100,i=1,p=1,q=1,C=1,c=24,r=16,s=120,v=80,m=")
        );
        assert!(text.ends_with("\x1b\\"));
        assert!(text.contains(";iVBORw"));
    }
}
