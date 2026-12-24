//! The 120x80 logical pixel canvas and its drawing primitives.

use crate::color::{clamp01, col_b, col_g, col_lerp, col_r, min255, rgb};

pub const W: usize = 120;
pub const H: usize = 80;
pub const NPIX: usize = W * H;

#[derive(Clone)]
pub struct Canvas {
    pub px: Vec<u32>,
}

pub fn can_new() -> Canvas {
    let mut c = Canvas {
        px: Vec::with_capacity(NPIX),
    };
    c.px.resize(NPIX, 0xff000000);
    c
}

pub fn can_clear(c: &mut Canvas, col: u32) {
    c.px.fill(col);
}

pub fn can_in(x: i64, y: i64) -> bool {
    x >= 0 && y >= 0 && x < W as i64 && y < H as i64
}

#[inline]
fn idx(x: i64, y: i64) -> usize {
    (y as usize) * W + x as usize
}

pub fn can_px(c: &mut Canvas, x: i64, y: i64, col: u32) {
    if can_in(x, y) {
        let i = idx(x, y);
        c.px[i] = col;
    }
}

pub fn can_get(c: &Canvas, x: i64, y: i64) -> u32 {
    if can_in(x, y) {
        c.px[idx(x, y)]
    } else {
        0
    }
}

/// Alpha-composites `col` over the existing pixel; `alpha` 0..1.
pub fn can_blend(c: &mut Canvas, x: i64, y: i64, col: u32, alpha: f64) {
    if can_in(x, y) && alpha > 0.0 {
        let i = idx(x, y);
        c.px[i] = col_lerp(c.px[i], col, alpha);
    }
}

/// Adds light to a pixel.
pub fn can_add(c: &mut Canvas, x: i64, y: i64, col: u32, alpha: f64) {
    if can_in(x, y) && alpha > 0.0 {
        let i = idx(x, y);
        let a = clamp01(alpha);
        let base = c.px[i];
        let r = col_r(base) as f64 + col_r(col) as f64 * a;
        let g = col_g(base) as f64 + col_g(col) as f64 * a;
        let b = col_b(base) as f64 + col_b(col) as f64 * a;
        c.px[i] = rgb(min255(r as u32), min255(g as u32), min255(b as u32));
    }
}

pub fn can_hline(c: &mut Canvas, x0: i64, x1: i64, y: i64, col: u32) {
    if !can_in(0, y) {
        return;
    }
    let a = if x0 < 0 { 0 } else { x0 };
    let b = if x1 > W as i64 - 1 { W as i64 - 1 } else { x1 };
    let mut x = a;
    while x <= b {
        let i = idx(x, y);
        c.px[i] = col;
        x += 1;
    }
}

pub fn can_vline(c: &mut Canvas, x: i64, y0: i64, y1: i64, col: u32) {
    if !can_in(x, 0) {
        return;
    }
    let a = if y0 < 0 { 0 } else { y0 };
    let b = if y1 > H as i64 - 1 { H as i64 - 1 } else { y1 };
    let mut y = a;
    while y <= b {
        let i = idx(x, y);
        c.px[i] = col;
        y += 1;
    }
}

pub fn can_rect(c: &mut Canvas, x: i64, y: i64, w: i64, h: i64, col: u32) {
    let mut yy = y;
    while yy < y + h {
        can_hline(c, x, x + w - 1, yy, col);
        yy += 1;
    }
}

pub fn can_frame(c: &mut Canvas, x: i64, y: i64, w: i64, h: i64, col: u32) {
    can_hline(c, x, x + w - 1, y, col);
    can_hline(c, x, x + w - 1, y + h - 1, col);
    can_vline(c, x, y, y + h - 1, col);
    can_vline(c, x + w - 1, y, y + h - 1, col);
}

pub fn can_line(c: &mut Canvas, x0: i64, y0: i64, x1: i64, y1: i64, col: u32) {
    let dx = if x1 >= x0 { x1 - x0 } else { x0 - x1 };
    let dy = if y1 >= y0 { y1 - y0 } else { y0 - y1 };
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx - dy;
    let mut x = x0;
    let mut y = y0;
    loop {
        can_px(c, x, y, col);
        if x == x1 && y == y1 {
            break;
        }
        let e2 = err * 2;
        if e2 > -dy {
            err -= dy;
            x += sx;
        }
        if e2 < dx {
            err += dx;
            y += sy;
        }
    }
}

/// Filled ellipse centered at `(cx, cy)` with radii `rx`, `ry`.
pub fn can_ellipse(c: &mut Canvas, cx: i64, cy: i64, rx: i64, ry: i64, col: u32) {
    if rx <= 0 || ry <= 0 {
        return;
    }
    let mut dy = -ry;
    while dy <= ry {
        let t = 1.0 - (dy as f64 * dy as f64) / (ry as f64 * ry as f64);
        let half = if t <= 0.0 {
            0
        } else {
            (rx as f64 * t.sqrt()) as i64
        };
        can_hline(c, cx - half, cx + half, cy + dy, col);
        dy += 1;
    }
}

/// Filled circle; radius `r` may be fractional.
pub fn can_disc(c: &mut Canvas, cx: i64, cy: i64, r: f64, col: u32) {
    if r <= 0.0 {
        return;
    }
    let ri = r.ceil() as i64;
    let mut dy = -ri;
    while dy <= ri {
        let mut dx = -ri;
        while dx <= ri {
            let d = (dx * dx + dy * dy) as f64;
            if d <= r * r {
                can_px(c, cx + dx, cy + dy, col);
            }
            dx += 1;
        }
        dy += 1;
    }
}

/// Soft round light: adds `col` with weight falling off from the center.
pub fn can_glow(c: &mut Canvas, cx: i64, cy: i64, r: f64, col: u32, strength: f64) {
    if r <= 0.0 {
        return;
    }
    let ri = r.ceil() as i64;
    let mut dy = -ri;
    while dy <= ri {
        let mut dx = -ri;
        while dx <= ri {
            let d = ((dx * dx + dy * dy) as f64).sqrt() / r;
            if d < 1.0 {
                let w = (1.0 - d) * (1.0 - d) * strength;
                can_add(c, cx + dx, cy + dy, col, w);
            }
            dx += 1;
        }
        dy += 1;
    }
}

#[allow(dead_code)]
pub fn can_blend_rect(c: &mut Canvas, x: i64, y: i64, w: i64, h: i64, col: u32, alpha: f64) {
    let mut yy = y;
    while yy < y + h {
        let mut xx = x;
        while xx < x + w {
            can_blend(c, xx, yy, col, alpha);
            xx += 1;
        }
        yy += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canvas_clears_plots_and_clips() {
        let mut c = can_new();
        can_clear(&mut c, 0x112233);
        assert_eq!(c.px.len(), NPIX);
        assert_eq!(NPIX, 9600);
        assert_eq!(W, 120);
        assert_eq!(H, 80);
        assert_eq!(can_get(&c, 0, 0), 0x112233);
        can_px(&mut c, W as i64 - 1, H as i64 - 1, 0xffffff);
        assert_eq!(can_get(&c, W as i64 - 1, H as i64 - 1), 0xffffff);
        can_px(&mut c, -1, 0, 0xffffff);
        can_px(&mut c, W as i64, 0, 0xffffff);
        assert_eq!(can_get(&c, W as i64, 0), 0);
        can_rect(&mut c, 10, 10, 4, 3, 0x00ff00);
        assert_eq!(can_get(&c, 10, 10), 0x00ff00);
        assert_eq!(can_get(&c, 13, 12), 0x00ff00);
        assert_eq!(can_get(&c, 14, 12), 0x112233);
        can_blend(&mut c, 0, 0, 0xffffff, 0.5);
        assert_eq!(can_get(&c, 0, 0), 0x889199);
        can_line(&mut c, 0, 20, 10, 20, 0xff0000);
        assert_eq!(can_get(&c, 5, 20), 0xff0000);
        can_ellipse(&mut c, 50, 40, 6, 3, 0x0000ff);
        assert_eq!(can_get(&c, 50, 40), 0x0000ff);
        assert_eq!(can_get(&c, 50, 43), 0x0000ff);
        assert_ne!(can_get(&c, 50, 44), 0x0000ff);
    }
}
