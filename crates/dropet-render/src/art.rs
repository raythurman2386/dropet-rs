//! The dropet pixel-art renderer: a 120x80 haemal diorama with the HUD, action bar, the
//! growing drop (radial-profile silhouette morphing, Blood-logo teardrop proportions, two
//! white tick eyes), orbiting status loops, particles and every action animation. Pure
//! function of `(PetState, PetFx, sleeping)`.

use dropet_core::blood::*;
use dropet_core::fx::*;
use dropet_core::pet::*;

use crate::canvas::*;
use crate::color::*;
use crate::font::*;
use crate::palette::*;

// ---- shapes -------------------------------------------------------------------------------
pub const SHAPE_DROP: u8 = 1;
pub const SHAPE_BLOB: u8 = 2;
pub const SHAPE_JAG: u8 = 3;

// ---- eye styles ---------------------------------------------------------------------------
pub const EYE_TICK: u8 = 0;
pub const EYE_WIDE: u8 = 1;
pub const EYE_BLINK: u8 = 2;
pub const EYE_FLAT: u8 = 3;
pub const EYE_HAPPY: u8 = 4;
pub const EYE_SLEEP: u8 = 5;
pub const EYE_ANGRY: u8 = 6;
pub const EYE_DIZZY: u8 = 7;
pub const EYE_SQUINT: u8 = 8;
pub const EYE_DEAD: u8 = 9;

// ---- mouth styles -------------------------------------------------------------------------
pub const MOUTH_NONE: u8 = 0;
pub const MOUTH_NEUTRAL: u8 = 1;
pub const MOUTH_SMILE: u8 = 2;
pub const MOUTH_OPEN: u8 = 3;
pub const MOUTH_SAD: u8 = 4;
pub const MOUTH_SLEEP: u8 = 5;
pub const MOUTH_FANG: u8 = 6;
pub const MOUTH_CHOMP: u8 = 7;

#[derive(Clone, Copy, Debug)]
struct StageSpec {
    shape: u8,
    r: f64,
    d: f64,
    sy: f64,
}

fn stage_spec(stage: u8, form: u8) -> StageSpec {
    if stage == STAGE_BABY {
        StageSpec {
            shape: SHAPE_DROP,
            r: 12.5,
            d: 1.12,
            sy: 1.0,
        }
    } else if stage == STAGE_CHILD {
        StageSpec {
            shape: SHAPE_BLOB,
            r: 14.5,
            d: 1.0,
            sy: 1.05,
        }
    } else if stage == STAGE_TEEN {
        StageSpec {
            shape: SHAPE_DROP,
            r: 14.5,
            d: 1.36,
            sy: 1.0,
        }
    } else if stage == STAGE_ADULT && form == FORM_CLOT {
        StageSpec {
            shape: SHAPE_BLOB,
            r: 17.0,
            d: 1.0,
            sy: 1.0,
        }
    } else if stage == STAGE_ADULT && form == FORM_CURDLE {
        StageSpec {
            shape: SHAPE_JAG,
            r: 16.5,
            d: 1.0,
            sy: 1.02,
        }
    } else if stage == STAGE_ADULT {
        StageSpec {
            shape: SHAPE_DROP,
            r: 14.5,
            d: 1.58,
            sy: 1.0,
        }
    } else {
        StageSpec {
            shape: SHAPE_DROP,
            r: 12.5,
            d: 1.12,
            sy: 1.0,
        }
    }
}

/// Radial profile (radius 1 = the body's big-circle radius).
fn shape_profile(shape: u8, a: f64, d: f64) -> f64 {
    if shape == SHAPE_DROP {
        let dd = if d < 1.04 { 1.04 } else { d };
        let b = 1.0 / dd;
        let sa = a.sin();
        if sa >= -b {
            return 1.0;
        }
        let aa = (1.0 - b * b).sqrt();
        // symmetric cone: the tangent lines on both sides use |cos θ|
        let den = aa * a.cos().abs() - b * sa;
        if den <= 0.08 {
            return dd;
        }
        let r = 1.0 / den;
        if r > dd {
            dd
        } else {
            r
        }
    } else if shape == SHAPE_BLOB {
        1.0 + 0.050 * (3.0 * a + 0.7).sin() + 0.028 * (2.0 * a - 0.4).cos()
    } else {
        1.0 + 0.085 * (5.0 * a).sin()
            + 0.060 * (3.0 * a + 1.0).sin()
            + 0.035 * (7.0 * a + 0.3).cos()
    }
}

// ---------------------------------------------------------------------------
// small math helpers
// ---------------------------------------------------------------------------

fn arc(u: f64) -> f64 {
    (clamp01(u) * std::f64::consts::PI).sin()
}

fn exp_out(u: f64) -> f64 {
    let x = clamp01(u);
    let a = 1.0 - x;
    1.0 - a * a * a
}

#[derive(Clone, Copy, Debug)]
struct Body {
    cx: f64,
    cy: f64,
    r: f64,
    sx: f64,
    sy: f64,
    sa: u8,
    sb: u8,
    da: f64,
    db: f64,
    morph: f64,
    wob: f64,
    t: f64,
}

fn body_inside(b: &Body, x: i64, y: i64) -> bool {
    let tx = (x as f64 + 0.5 - b.cx) / b.sx;
    let ty = (y as f64 + 0.5 - b.cy) / b.sy;
    let r2 = tx * tx + ty * ty;
    let lim = b.r * 1.95;
    if r2 > lim * lim {
        return false;
    }
    let r = r2.sqrt();
    if r < 0.0001 {
        return true;
    }
    let a = ty.atan2(tx);
    let p0 = shape_profile(b.sa, a, b.da);
    let p1 = shape_profile(b.sb, a, b.db);
    let p = p0 + (p1 - p0) * b.morph;
    let mut rr = p * b.r;
    if b.wob != 0.0 {
        let w = 0.5 * (2.0 * a + b.t * 2.2 + 0.6).sin() + 0.5 * (3.0 * a - b.t * 1.7).sin();
        rr *= 1.0 + b.wob * w;
    }
    r <= rr
}

/// Soft blended ellipse (shadow, puddles).
fn fill_ellipse_blend(c: &mut Canvas, cx: i64, cy: i64, rx: f64, ry: f64, col: u32, alpha: f64) {
    if rx <= 0.0 || ry <= 0.0 || alpha <= 0.0 {
        return;
    }
    let x0 = (cx as f64 - rx).floor() as i64;
    let x1 = (cx as f64 + rx).ceil() as i64;
    let y0 = (cy as f64 - ry).floor() as i64;
    let y1 = (cy as f64 + ry).ceil() as i64;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = (x as f64 + 0.5 - cx as f64) / rx;
            let dy = (y as f64 + 0.5 - cy as f64) / ry;
            if dx * dx + dy * dy <= 1.0 {
                can_blend(c, x, y, col, alpha);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// backdrop: abyss gradient, red halo, spores, ledge, candle, poops
// ---------------------------------------------------------------------------

fn draw_bg(c: &mut Canvas, sleeping: bool, t: f64) {
    for y in 13i64..67 {
        let f = (y - 13) as f64 / 53.0;
        let mut col = col_lerp(SCENE_TOP, SCENE_BOT, f);
        if sleeping {
            col = col_mul(col, 0.72);
        }
        can_hline(c, 0, 119, y, col);
    }
    // faint crimson halo behind where the pet stands
    let mut hs: f64 = 0.30;
    if sleeping {
        hs = 0.16;
    }
    can_glow(
        c,
        60,
        38,
        34.0,
        if sleeping { 0x161c38 } else { HALO_RED },
        hs,
    );
    // drifting spores / dust motes
    let n = 26i64;
    for i in 0..n {
        let hx = hash01(i as u64, 17);
        let hy = hash01(i as u64, 29);
        let sp = 0.3 + 0.6 * hash01(i as u64, 41);
        let drift = fract(t * (0.35 + 0.5 * hash01(i as u64, 53)) + hy * 10.0);
        let x = (hx * 120.0).floor() as i64;
        let yy = 60.0 - drift * 45.0;
        let yv = yy.floor() as i64;
        let tw = 0.35 + 0.65 * (t * sp * 1.7 + i as f64).sin().abs();
        let col = if i % 5 == 0 {
            0x7a4568
        } else if i % 3 == 0 {
            0x5a3050
        } else {
            0x3c2240
        };
        can_blend(c, x, yv, col, 0.35 + 0.45 * tw);
    }
    // a rare tiny teal mote drifting past
    let tx = 10.0 + ((t * 3.1) % 100.0);
    let ty = 23.0 + 3.5 * (t * 0.8).sin();
    can_blend(c, tx as i64, ty as i64, 0x2ad4c8, 0.28);
}

fn draw_floor(c: &mut Canvas, sleeping: bool) {
    for y in 61i64..67 {
        let f = (y - 61) as f64 / 5.0;
        let mut col = col_lerp(FLOOR_TOP, FLOOR_DARK, f);
        if sleeping {
            col = col_mul(col, 0.72);
        }
        can_hline(c, 0, 119, y, col);
    }
    // top lip, broken by a few pebbles/glints
    for x in 0i64..120 {
        let h = hash01(x as u64, 11);
        let col = if h > 0.86 { FLOOR_GLINT } else { FLOOR_LINE };
        can_px(c, x, 61, if sleeping { col_mul(col, 0.72) } else { col });
    }
    // sparse floor speckles
    for i in 0i64..20 {
        let fx_ = 4 + hash_below(i as u64, 5, 112) as i64;
        let fy = 63 + hash_below(i as u64, 9, 3) as i64;
        can_blend(c, fx_, fy, 0x2c1628, 0.6);
    }
    // sanguine puddle smear left of the pet
    let p = 0x2a0d1a;
    can_blend(c, 39, 62, p, 0.6);
    can_blend(c, 40, 62, p, 0.45);
    can_blend(c, 41, 63, p, 0.4);
    can_blend(c, 42, 63, p, 0.35);
}

/// A little candle on the right of the ledge: warm contrast, flickers, sleeps dimmer.
fn draw_candle(c: &mut Canvas, sleeping: bool, t: f64) {
    let flick = 0.55 + 0.35 * (t * 9.0 + 1.3).sin() * (t * 13.0).sin() + 0.1 * (t * 23.0).sin();
    let mut glow = 0.5 * flick;
    if sleeping {
        glow *= 0.5;
    }
    can_glow(c, 104, 53, 12.0, 0x6a3410, glow);
    // wax body
    let wax = if sleeping { 0x9e9086 } else { 0xd9ccb8 };
    let wax_hi = if sleeping { 0xc2b4a7 } else { 0xf5ecdc };
    can_rect(c, 103, 56, 3, 4, wax);
    can_px(c, 103, 56, wax_hi);
    can_px(c, 103, 57, wax_hi);
    can_px(c, 105, 59, 0x8c7d74);
    can_px(c, 105, 56, 0xbfae9e);
    // wick + flame
    can_px(c, 104, 55, 0x3a2a24);
    if !sleeping {
        let fy = if flick > 0.55 { 51 } else { 52 };
        can_px(c, 104, 54, 0xff8a3c);
        can_px(c, 104, fy, 0xffd166);
        can_px(c, 104, fy - 1, 0xfff0c0);
        if flick > 0.75 {
            can_px(c, 103, 54, 0x8a3a18);
        }
    } else {
        can_px(c, 104, 54, 0x4a3a44);
        can_blend(c, 104, 52, SMOKE, 0.5);
        can_blend(c, 105, 49, SMOKE, 0.35);
    }
}

/// Poop piles stay on the ledge; candle lives near x=104.
fn poop_slot_x(i: u8) -> i64 {
    if i == 0 {
        15
    } else if i == 1 {
        25
    } else {
        92
    }
}

fn draw_poops(c: &mut Canvas, count: u8, sleeping: bool, t: f64) {
    let n = if count > 3 { 3 } else { count };
    for i in 0..n {
        let x = poop_slot_x(i);
        let dark = 0x2c110d;
        let mid = if sleeping { 0x4a2a22 } else { 0x6a3526 };
        let hi = if sleeping { 0x5e3a30 } else { 0x9a5538 };
        // 6x3 stylised swirl on the ledge (top row 58, base row 60)
        can_px(c, x + 2, 58, mid);
        can_px(c, x + 3, 58, hi);
        can_hline(c, x, x + 5, 59, mid);
        can_px(c, x, 59, dark);
        can_px(c, x + 2, 59, hi);
        can_hline(c, x - 1, x + 6, 60, dark);
        can_px(c, x + 2, 60, mid);
        can_px(c, x + 3, 60, mid);
        can_px(c, x + 4, 60, mid);
        // stink wisps
        if !sleeping {
            for k in 0i64..2 {
                let ph = fract(t * 0.55 + i as f64 * 0.3 + k as f64 * 0.5);
                let sx = x + 2 + k + ((ph * 4.0 + k as f64).sin() * 1.5) as i64;
                let sy = 56 - (ph * 8.0) as i64;
                can_blend(c, sx, sy, 0x7c9a62, (1.0 - ph) * 0.55);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// HUD (top) and action bar (bottom)
// ---------------------------------------------------------------------------

fn heart_mask_row(row: i64) -> u32 {
    match row {
        0 => 0b01110,
        1 => 0b11111,
        2 => 0b11111,
        3 => 0b01110,
        _ => 0b00100,
    }
}

fn draw_heart5(c: &mut Canvas, x: i64, y: i64, col: u32) {
    for r in 0i64..5 {
        let bits = heart_mask_row(r);
        for b in 0i64..5 {
            let mask = (bits >> (4 - b)) & 1;
            if mask == 1 {
                can_px(c, x + b, y + r, col);
            }
        }
    }
}

fn draw_hud(c: &mut Canvas, p: &PetState, fx: &PetFx, sleeping: bool, t: f64) {
    can_rect(c, 0, 0, 120, 13, HUD_BG);
    can_hline(c, 0, 119, 12, HUD_LINE);
    let egg = p.stage == STAGE_EGG;
    let hf = if p.dead || egg {
        0
    } else {
        hearts_shown(p.hunger)
    };
    let jf = if p.dead || egg {
        0
    } else {
        hearts_shown(p.joy)
    };
    for k in 0i64..4 {
        let hx = 6 + k * 7;
        let jx = 40 + k * 7;
        let hc = if (k as u64) < hf {
            HEART_HUNGER
        } else {
            HEART_HUNGER_EMPTY
        };
        let jc = if (k as u64) < jf {
            HEART_JOY
        } else {
            HEART_JOY_EMPTY
        };
        draw_heart5(c, hx, 3, if p.dead { col_mul(hc, 0.55) } else { hc });
        draw_heart5(c, jx, 3, if p.dead { col_mul(jc, 0.55) } else { jc });
    }
    // tiny separator dot between the hunger and joy groups
    can_px(c, 35, 5, 0x4a2b44);
    // stage / form label, right aligned to x=116
    let label = pet_label(p);
    let lw = font_width(label, 1);
    let mut lx = 116 - lw;
    if lx < 70 {
        lx = 70;
    }
    let mut lc = HUD_TEXT;
    if p.dead {
        lc = 0x9a8792;
    } else if sleeping {
        lc = 0x8f7a94;
    } else if p.stage == STAGE_ADULT && p.form == FORM_SANGUINE {
        lc = GOLD;
    } else if p.stage == STAGE_ADULT && p.form == FORM_CURDLE {
        lc = 0xe69aa6;
    }
    font_draw(c, lx, 3, 1, label, lc);
    // blood type code just left of the stage label (once hatched)
    if p.stage != STAGE_EGG && !p.dead && p.blood < BLOOD_COUNT {
        let tcode = blood_code(p.blood);
        let tw = font_width(tcode, 1);
        let tx = lx - 4 - tw;
        if tx >= 67 {
            let bp = pal_blood(p.blood);
            let tc = if sleeping {
                col_mul(bp.hi, 0.72)
            } else {
                bp.hi
            };
            font_draw(c, tx, 3, 1, tcode, tc);
            if blood_is_rare(p.blood) && !sleeping {
                can_px(c, tx - 3, 3, bp.glint);
                can_px(c, tx - 2, 4, bp.hi);
                can_px(c, tx - 3, 5, bp.glint);
            }
        }
    }

    // progress rail (rows 10-11, 108 px wide)
    can_hline(c, 6, 113, 10, BAR_TRACK);
    can_hline(c, 6, 113, 11, col_mul(BAR_TRACK, 0.75));
    let prog = clamp01(fx.progress);
    let fill_w = (108.0 * prog).round() as i64;
    if fill_w > 0 {
        let c0 = if p.stage == STAGE_ADULT && p.form == FORM_SANGUINE {
            GOLD
        } else {
            BLOOD
        };
        let c1 = if p.stage == STAGE_ADULT && p.form == FORM_SANGUINE {
            GOLD_HI
        } else {
            GOLD
        };
        let mut bar = col_lerp(c0, c1, 0.35 + 0.35 * (t * 1.6).sin().abs());
        if p.dead {
            bar = 0x4a3c46;
        } else if sleeping {
            bar = col_mul(bar, 0.7);
        }
        can_hline(c, 6, 6 + fill_w - 1, 10, bar);
        can_hline(c, 6, 6 + fill_w - 1, 11, col_mul(bar, 0.72));
        // bright leading pixel
        let lx2 = 6 + fill_w - 1;
        if lx2 <= 113 {
            can_px(c, lx2, 10, col_lerp(bar, 0xffffff, 0.55));
        }
    }
    // tiny stage tick marks at 25/50/75% (subtle)
    for tx in [33i64, 60, 87] {
        if p.stage >= STAGE_BABY && p.stage < STAGE_ADULT && !p.dead {
            can_px(c, tx, 10, 0x4a2b44);
        }
    }
}

/// Where a bar button starts (x) or 0 if none. Shared with host click mappers.
pub fn button_x(index: u8) -> i64 {
    match index {
        ACT_FEED => 4,
        ACT_PLAY => 32,
        ACT_POKE => 60,
        ACT_CLEAN => 88,
        _ => 0,
    }
}

/// Maps a logical canvas tap to an action button (0 = no button). The bottom bar starts at
/// row 67; each button is 26 px wide and 8 px tall.
pub fn button_hit(x: f64, y: f64) -> u8 {
    if y < 67.0 || y >= 80.0 {
        return ACT_NONE;
    }
    let xi = x.floor() as i64;
    if (4..30).contains(&xi) {
        ACT_FEED
    } else if (32..58).contains(&xi) {
        ACT_PLAY
    } else if (60..86).contains(&xi) {
        ACT_POKE
    } else if (88..114).contains(&xi) {
        ACT_CLEAN
    } else {
        ACT_NONE
    }
}

fn draw_button(c: &mut Canvas, bx: i64, label: &str, active: bool, dim: bool, accent: u32) {
    let bcol = if active {
        col_lerp(BAR_BG, accent, 0.22)
    } else {
        BAR_BG
    };
    let border = if active {
        accent
    } else if dim {
        0x281824
    } else {
        BAR_LINE
    };
    can_rect(c, bx, 70, 26, 8, bcol);
    can_frame(c, bx, 70, 26, 8, border);
    can_hline(
        c,
        bx + 1,
        bx + 24,
        71,
        if active {
            col_lerp(bcol, accent, 0.35)
        } else if dim {
            0x1e111c
        } else {
            BAR_HI
        },
    );
    let lc = if active {
        0xf6f0ff
    } else if dim {
        BAR_DIM
    } else {
        BAR_LABEL
    };
    let lw = font_width(label, 1);
    let lx = bx + (26 - lw) / 2;
    font_draw(c, lx, 72, 1, label, lc);
}

fn draw_bar(c: &mut Canvas, p: &PetState, fx: &PetFx, sleeping: bool, t: f64) {
    can_rect(c, 0, 67, 120, 13, 0x0e0714);
    can_hline(c, 0, 119, 67, 0x2e1626);
    let dead = p.dead;
    let playing = fx.play_start >= 0.0 && t >= fx.play_start && t <= fx.play_end && !dead;
    let dim = sleeping || dead || p.stage == STAGE_EGG;
    let feed_lbl = "FEED";
    let play_lbl = "PLAY";
    let poke_lbl = if dead { "NEW" } else { "POKE" };
    let wash_lbl = "WASH";
    let feed_act = t - fx.feed_at >= 0.0 && t - fx.feed_at < 0.3;
    let clean_act = t - fx.clean_at >= 0.0 && t - fx.clean_at < 0.3;
    let poke_act = t - fx.poke_at >= 0.0 && t - fx.poke_at < 0.22;
    draw_button(
        c,
        button_x(ACT_FEED),
        feed_lbl,
        feed_act && !dead,
        dim && !feed_act,
        ROSE,
    );
    draw_button(
        c,
        button_x(ACT_PLAY),
        play_lbl,
        playing,
        dim && !playing,
        TEAL,
    );
    draw_button(
        c,
        button_x(ACT_POKE),
        poke_lbl,
        dead || poke_act,
        (dim && !dead) || playing,
        GOLD,
    );
    draw_button(
        c,
        button_x(ACT_CLEAN),
        wash_lbl,
        clean_act && !dead,
        dim && !clean_act,
        TEAL,
    );
}

// ---------------------------------------------------------------------------
// the egg
// ---------------------------------------------------------------------------

fn egg_inside(cx: f64, cy: f64, rx: f64, ry: f64, rot: f64, x: i64, y: i64) -> bool {
    let dx = x as f64 + 0.5 - cx;
    let dy = y as f64 + 0.5 - cy;
    let co = rot.cos();
    let si = rot.sin();
    let lx = dx * co + dy * si;
    let ly = -dx * si + dy * co;
    // slightly tapered top
    let rxe = rx * (1.0 - 0.10 * (ly / ry));
    let ex = lx / rxe;
    let ey = ly / ry;
    ex * ex + ey * ey <= 1.0
}

fn egg_point(cx: f64, cy: f64, rx: f64, ry: f64, rot: f64, nx: f64, ny: f64) -> (i64, i64) {
    let dx = nx * rx;
    let dy = ny * ry;
    let co = rot.cos();
    let si = rot.sin();
    let lx = dx * co - dy * si;
    let ly = dx * si + dy * co;
    ((cx + lx).round() as i64, (cy + ly).round() as i64)
}

#[allow(clippy::too_many_arguments)]
fn draw_egg(c: &mut Canvas, cx: f64, cy: f64, rx: f64, ry: f64, rot: f64, cracks: u8, pulse: f64) {
    if pulse > 0.02 {
        can_glow(
            c,
            cx.round() as i64,
            cy.round() as i64,
            rx * 2.3,
            0x6a1424,
            pulse * 0.8,
        );
    }
    let x0 = (cx - rx - 3.0).floor() as i64;
    let x1 = (cx + rx + 3.0).ceil() as i64;
    let y0 = (cy - ry - 3.0).floor() as i64;
    let y1 = (cy + ry + 3.0).ceil() as i64;
    // fill
    for y in y0..=y1 {
        for x in x0..=x1 {
            if egg_inside(cx, cy, rx, ry, rot, x, y) {
                let dx = (x as f64 + 0.5 - cx) / rx;
                let dy = (y as f64 + 0.5 - cy) / ry;
                let q = (dx * dx + dy * dy).sqrt();
                let mut col = BLOOD;
                if q > 0.84 && dy > 0.15 {
                    col = BLOOD_SHADE;
                }
                can_px(c, x, y, col);
            }
        }
    }
    // outline
    for y in y0..=y1 {
        for x in x0..=x1 {
            if egg_inside(cx, cy, rx, ry, rot, x, y) {
                let edge = !egg_inside(cx, cy, rx, ry, rot, x + 1, y)
                    || !egg_inside(cx, cy, rx, ry, rot, x - 1, y)
                    || !egg_inside(cx, cy, rx, ry, rot, x, y + 1)
                    || !egg_inside(cx, cy, rx, ry, rot, x, y - 1);
                if edge {
                    can_px(c, x, y, BLOOD_OUTLINE);
                }
            }
        }
    }
    // speckles
    let spots: [(f64, f64, i64); 8] = [
        (-0.38, -0.28, 1),
        (0.20, -0.48, 2),
        (0.48, 0.10, 1),
        (-0.18, 0.44, 2),
        (0.10, 0.58, 1),
        (-0.55, 0.14, 2),
        (0.30, 0.34, 1),
        (-0.05, -0.02, 1),
    ];
    for sp in spots {
        let (px, py) = egg_point(cx, cy, rx, ry, rot, sp.0, sp.1);
        if egg_inside(cx, cy, rx, ry, rot, px, py) {
            can_px(c, px, py, if sp.2 == 1 { 0x9a1228 } else { 0xff9aab });
            if sp.2 == 2 {
                can_px(c, px + 1, py, 0x9a1228);
            }
        }
    }
    // glossy highlight
    let (gx, gy) = egg_point(cx, cy, rx, ry, rot, -0.42, -0.45);
    can_px(c, gx, gy, 0xffc2cd);
    can_px(c, gx + 1, gy, 0xffc2cd);
    can_px(c, gx, gy + 1, 0xffc2cd);
    let (gx2, gy2) = egg_point(cx, cy, rx, ry, rot, -0.55, -0.22);
    can_px(c, gx2, gy2, 0xff9aab);
    // cracks (one or two fissures with a hot core)
    if cracks >= 1 {
        let pts1: [(f64, f64); 5] = [
            (0.02, -0.82),
            (0.16, -0.60),
            (-0.02, -0.42),
            (0.18, -0.22),
            (0.04, -0.06),
        ];
        let mut prev_x = 0;
        let mut prev_y = 0;
        let mut first = true;
        for pt in pts1 {
            let (px, py) = egg_point(cx, cy, rx, ry, rot, pt.0, pt.1);
            if !first {
                can_line(c, prev_x, prev_y, px, py, 0xffd9e2);
            }
            can_px(c, px, py, 0xfff3f6);
            prev_x = px;
            prev_y = py;
            first = false;
        }
        let (bx, by) = egg_point(cx, cy, rx, ry, rot, 0.18, -0.22);
        can_px(c, bx + 1, by + 1, BLOOD_OUTLINE);
    }
    if cracks >= 2 {
        let pts2: [(f64, f64); 4] = [(0.16, -0.60), (0.34, -0.52), (0.42, -0.34), (0.52, -0.28)];
        let mut prev_x = 0;
        let mut prev_y = 0;
        let mut first = true;
        for pt in pts2 {
            let (px, py) = egg_point(cx, cy, rx, ry, rot, pt.0, pt.1);
            if !first {
                can_line(c, prev_x, prev_y, px, py, 0xffd9e2);
            }
            can_px(c, px, py, 0xfff3f6);
            prev_x = px;
            prev_y = py;
            first = false;
        }
    }
}

fn draw_egg_shards(c: &mut Canvas, cx: f64, cy: f64, age: f64, blood: u8) {
    if age < 0.0 || age >= 0.75 {
        return;
    }
    let u = age / 0.75;
    let out = exp_out(u);
    let bp = pal_blood(blood);
    for k in 0i64..7 {
        let ang = -2.9 + k as f64 * 0.92 + 0.3 * hash01(k as u64, 3);
        let sp = 20.0 + 22.0 * hash01(k as u64, 7);
        let x = cx + ang.cos() * (4.0 + sp * out) * 1.85;
        let y = cy - 2.5 + ang.sin() * (4.0 + sp * out) - 5.0 * arc(u) + 32.0 * u * u;
        let alpha = 1.0 - u;
        let col = if k % 2 == 0 { bp.hi } else { bp.base };
        let xi = x.round() as i64;
        let yi = y.round() as i64;
        can_blend(c, xi, yi, col, alpha);
        can_blend(c, xi + 1, yi, col, alpha * 0.8);
        can_blend(c, xi, yi + 1, col, alpha * 0.7);
        if k % 3 == 0 {
            can_blend(c, xi + 1, yi + 1, bp.glint, alpha);
        }
    }
}

// ---------------------------------------------------------------------------
// eyes & mouth
// ---------------------------------------------------------------------------

/// A slanted rounded bar: the Grok Bot tick mark.
fn draw_tick(c: &mut Canvas, x0: f64, y0: f64, x1: f64, y1: f64, thick: i64, col: u32) {
    let th = if thick < 1 { 1 } else { thick };
    let ax = x0.round() as i64;
    let ay = y0.round() as i64;
    let bx = x1.round() as i64;
    let by = y1.round() as i64;
    for k in 0i64..th {
        let off = k - (th - 1) / 2;
        can_line(c, ax + off, ay, bx + off, by, col);
    }
    // round caps: nudge one pixel past each end
    if th >= 2 {
        can_px(c, ax, ay, col);
        can_px(c, bx, by, col);
        if th >= 3 {
            can_px(c, ax - 1, ay, col);
            can_px(c, ax + 1, ay, col);
            can_px(c, bx - 1, by, col);
            can_px(c, bx + 1, by, col);
        }
    }
}

fn eye_thick(r: f64) -> i64 {
    if r >= 16.0 {
        3
    } else if r >= 10.75 {
        2
    } else {
        1
    }
}

fn hair_for(r: f64, style: u8) -> i64 {
    if style == EYE_HAPPY || style == EYE_SLEEP || style == EYE_DIZZY || style == EYE_DEAD {
        if r >= 15.5 {
            2
        } else {
            1
        }
    } else {
        eye_thick(r)
    }
}

/// Draws the pair of slanted tick eyes.
#[allow(clippy::too_many_arguments)]
fn draw_eyes(
    c: &mut Canvas,
    ex: f64,
    ey: f64,
    r: f64,
    sx: f64,
    sy: f64,
    style: u8,
    twitch: f64,
    _t: f64,
) {
    // Curved styles need a wider gap so the two marks never merge into one squiggle.
    let sep_mul = if style == EYE_HAPPY
        || style == EYE_SLEEP
        || style == EYE_SQUINT
        || style == EYE_DIZZY
        || style == EYE_DEAD
    {
        1.28
    } else {
        1.0
    };
    let sep = 0.215 * r * sx * sep_mul;
    let lcx = ex - sep;
    let rcx = ex + sep + twitch;
    let lcy = ey + 0.5;
    let rcy = ey - 0.5;
    let thick = hair_for(r, style);
    let col = if style == EYE_DEAD {
        0x9a8e98
    } else {
        WHITE_EYE
    };
    let l_len = if r * 0.42 > 3.4 { r * 0.42 } else { 3.4 };
    let r_len = l_len * 0.9;

    if style == EYE_HAPPY {
        let w = 0.165 * r * sx;
        let h = 0.17 * r * sy;
        let th = if r >= 14.5 { 2 } else { 1 };
        draw_tick(c, lcx - w, lcy + h, lcx, lcy - h, th, col);
        draw_tick(c, lcx, lcy - h, lcx + w, lcy + h, th, col);
        draw_tick(c, rcx - w, rcy + h, rcx, rcy - h, th, col);
        draw_tick(c, rcx, rcy - h, rcx + w, rcy + h, th, col);
        return;
    }
    if style == EYE_SLEEP {
        let w = 0.165 * r * sx;
        let h = 0.095 * r * sy;
        let th = if r >= 14.5 { 2 } else { 1 };
        draw_tick(c, lcx - w, lcy - h, lcx, lcy + h, th, col);
        draw_tick(c, lcx, lcy + h, lcx + w, lcy - h, th, col);
        draw_tick(c, rcx - w, rcy - h, rcx, rcy + h, th, col);
        draw_tick(c, rcx, rcy + h, rcx + w, rcy - h, th, col);
        return;
    }
    if style == EYE_DIZZY || style == EYE_DEAD {
        let w = 0.12 * r * sx;
        let h = 0.14 * r * sy;
        let th = hair_for(r, style);
        draw_tick(c, lcx - w, lcy - h, lcx + w, lcy + h, th, col);
        draw_tick(c, lcx + w, lcy - h, lcx - w, lcy + h, th, col);
        draw_tick(c, rcx - w, rcy - h, rcx + w, rcy + h, th, col);
        draw_tick(c, rcx + w, rcy - h, rcx - w, rcy + h, th, col);
        return;
    }
    if style == EYE_SQUINT {
        let w = 0.16 * r * sx;
        let h = 0.14 * r * sy;
        let th = if r >= 14.5 { 2 } else { 1 };
        draw_tick(c, lcx - w, lcy - h, lcx + w * 0.7, lcy, th, col);
        draw_tick(c, lcx + w * 0.7, lcy, lcx - w, lcy + h, th, col);
        draw_tick(c, rcx + w, rcy - h, rcx - w * 0.7, rcy, th, col);
        draw_tick(c, rcx - w * 0.7, rcy, rcx + w, rcy + h, th, col);
        return;
    }
    if style == EYE_FLAT {
        let w = 0.17 * r * sx;
        let drop = 0.04 * r * sy;
        draw_tick(c, lcx - w, lcy + drop, lcx + w, lcy - drop, 1, col);
        draw_tick(c, rcx - w, rcy + drop, rcx + w, rcy - drop, 1, col);
        // heavy half-lid line under each dash
        can_px(c, lcx.round() as i64, lcy.round() as i64 + 1, 0x9a8a9c);
        can_px(c, rcx.round() as i64, rcy.round() as i64 + 1, 0x9a8a9c);
        return;
    }
    if style == EYE_BLINK {
        let w = 0.15 * r * sx;
        draw_tick(c, lcx - w, lcy, lcx + w, lcy, thick, col);
        draw_tick(c, rcx - w * 0.9, rcy, rcx + w * 0.9, rcy, thick, col);
        return;
    }
    if style == EYE_ANGRY {
        // flipped ticks (//) leaning inward
        let tl = l_len * 0.85;
        let tr = r_len * 0.85;
        let lean = 0.36;
        draw_tick(
            c,
            lcx + lean * tl * 0.5,
            lcy - tl * 0.5,
            lcx - lean * tl * 0.5,
            lcy + tl * 0.5,
            thick,
            col,
        );
        draw_tick(
            c,
            rcx + lean * tr * 0.5,
            rcy - tr * 0.5,
            rcx - lean * tr * 0.5,
            rcy + tr * 0.5,
            thick,
            col,
        );
        // brow pixels
        can_px(
            c,
            (lcx - 0.09 * r * sx).round() as i64,
            (lcy - 0.24 * r * sy).round() as i64,
            0x9a8a9c,
        );
        can_px(
            c,
            (rcx + 0.09 * r * sx).round() as i64,
            (rcy - 0.24 * r * sy).round() as i64,
            0x9a8a9c,
        );
        return;
    }
    // EYE_TICK / EYE_WIDE: the signature pair of leaning ticks, right one shorter/higher
    let mut l = l_len;
    let mut rr = r_len;
    if style == EYE_WIDE {
        l *= 1.14;
        rr *= 1.14;
    }
    let lean = 0.42;
    let lx0 = lcx - lean * l * 0.5;
    let lx1 = lcx + lean * l * 0.5;
    let ly0 = lcy - l * 0.5;
    let ly1 = lcy + l * 0.5;
    let rx0 = rcx - lean * rr * 0.5;
    let rx1 = rcx + lean * rr * 0.5;
    let ry0 = rcy - rr * 0.5;
    let ry1 = rcy + rr * 0.5;
    draw_tick(c, lx0, ly0, lx1, ly1, thick, col);
    draw_tick(c, rx0, ry0, rx1, ry1, thick, col);
    // tiny warm glint on the left eye at the top
    if thick >= 2 {
        can_px(c, lx0.round() as i64, ly0.round() as i64, 0xffffff);
    }
}

fn draw_mouth(c: &mut Canvas, mx: f64, my: f64, r: f64, style: u8) {
    let x = mx.round() as i64;
    let y = my.round() as i64;
    if style == MOUTH_NEUTRAL {
        can_hline(c, x - 1, x, y, MOUTH_DARK);
    } else if style == MOUTH_SMILE {
        can_px(c, x - 1, y, MOUTH_DARK);
        can_px(c, x, y + 1, MOUTH_DARK);
        can_px(c, x + 1, y, MOUTH_DARK);
    } else if style == MOUTH_FANG {
        can_px(c, x - 1, y, MOUTH_DARK);
        can_px(c, x, y + 1, MOUTH_DARK);
        can_px(c, x + 1, y, MOUTH_DARK);
        can_px(c, x + 1, y + 2, TOOTH);
    } else if style == MOUTH_OPEN {
        can_rect(c, x - 1, y, 3, 2, MOUTH_DARK);
        can_px(c, x, y + 1, TONGUE);
        if r >= 11.5 {
            can_px(c, x - 1, y, TOOTH);
        }
    } else if style == MOUTH_SAD {
        can_px(c, x - 1, y + 1, MOUTH_DARK);
        can_px(c, x, y, MOUTH_DARK);
        can_px(c, x + 1, y + 1, MOUTH_DARK);
    } else if style == MOUTH_SLEEP {
        can_px(c, x, y, MOUTH_DARK);
        can_px(c, x + 1, y, MOUTH_DARK);
    } else if style == MOUTH_CHOMP {
        can_hline(c, x - 1, x + 1, y, MOUTH_DARK);
        can_px(c, x, y + 1, TOOTH);
    }
}

// ---------------------------------------------------------------------------
// the pet
// ---------------------------------------------------------------------------

fn play_is_active(fx: &PetFx, t: f64) -> bool {
    fx.play_start >= 0.0 && t >= fx.play_start && t <= fx.play_end
}

fn draw_shadow(c: &mut Canvas, p: &PetState, fx: &PetFx, sleeping: bool, t: f64) {
    if p.dead {
        fill_ellipse_blend(c, 60, 62, 12.5, 2.4, 0x07040b, 0.55);
        return;
    }
    let spec = if p.stage == STAGE_EGG {
        StageSpec {
            shape: SHAPE_DROP,
            r: 10.5,
            d: 1.0,
            sy: 1.0,
        }
    } else {
        stage_spec(p.stage, p.form)
    };
    if p.stage == STAGE_EGG {
        fill_ellipse_blend(c, 60, 62, spec.r * 0.95, 2.4, 0x07040b, 0.5);
        return;
    }
    // shrink the shadow while the pet is in the air (pokes, play, evolution)
    let mut lift = 0.0;
    let pa = t - fx.poke_at;
    if (0.0..POKE_SECS).contains(&pa) {
        lift += arc(pa / POKE_SECS) * 0.55;
    }
    if play_is_active(fx, t) {
        lift += (t * 4.6 + 0.3).sin().abs() * 0.18;
    }
    let ev = t - fx.evolve_at;
    if fx.evolve_to > 0 && (0.0..EVOLVE_SECS).contains(&ev) {
        lift += arc(ev / EVOLVE_SECS) * 0.45;
    }
    let mut rx = spec.r * 0.95 * (1.0 - lift * 0.5);
    if p.stage == STAGE_CHILD || (p.stage == STAGE_ADULT && p.form == FORM_CLOT) {
        rx = spec.r * 1.02 * (1.0 - lift * 0.5);
    }
    if sleeping {
        rx *= 1.05;
    }
    fill_ellipse_blend(c, 60, 62, rx, 2.4, 0x07040b, 0.52);
}

/// Main pet renderer: chooses the face, body motion, palette and ornaments from the state.
fn draw_pet(c: &mut Canvas, p: &PetState, fx: &PetFx, sleeping: bool) {
    let t = fx.t;
    let cx0 = 60.0;
    let base_y = 60.0;

    // ---------------- EGG ----------------
    if p.stage == STAGE_EGG && !p.dead {
        let pa = t - fx.poke_at;
        let mut rot = (t * 2.4).sin() * 0.038;
        let mut hop = 0.0;
        if (0.0..POKE_SECS).contains(&pa) {
            let u = pa / POKE_SECS;
            rot += 0.16 * (pa * 27.0).sin() * (-pa * 7.0).exp();
            hop -= arc(u) * 2.2;
        }
        let cr = if p.egg_pokes >= 2 {
            2
        } else if p.egg_pokes == 1 || fx.progress > 0.82 {
            1
        } else {
            0
        };
        let mut pulse = 0.18 + 0.12 * (t * 2.4).sin();
        if cr >= 2 {
            pulse += 0.22 * (0.5 + 0.5 * (t * 6.0).sin());
        }
        draw_egg(c, cx0, 47.2 + hop, 10.5, 12.9, rot, cr, pulse);
        return;
    }

    // ---------------- body specs & morph ----------------
    let dead = p.dead;
    let ev_age = t - fx.evolve_at;
    let morphing = !dead && fx.evolve_to != 0 && (0.0..EVOLVE_SECS).contains(&ev_age);
    let ms = if morphing {
        smooth(clamp01(ev_age / EVOLVE_SECS))
    } else {
        1.0
    };
    let cur_spec = if dead {
        StageSpec {
            shape: SHAPE_DROP,
            r: 11.2,
            d: 1.06,
            sy: 0.62,
        }
    } else {
        stage_spec(p.stage, p.form)
    };
    let old_stage = if fx.evolve_from >= STAGE_BABY && fx.evolve_from <= STAGE_TEEN {
        fx.evolve_from
    } else {
        p.stage
    };
    let old_spec = if morphing {
        stage_spec(old_stage, fx.evolve_from_form)
    } else {
        cur_spec
    };
    let cur_pal = if dead {
        pal_dead()
    } else {
        pal_for(p.stage, p.form, p.blood)
    };
    let old_pal = if morphing {
        pal_for(old_stage, fx.evolve_from_form, p.blood)
    } else {
        cur_pal
    };
    let pal = pal_lerp(old_pal, cur_pal, ms);

    // hatch pop-in
    let ha = t - fx.hatch_at;
    let mut pop: f64 = 1.0;
    if p.stage == STAGE_BABY && (0.0..0.55).contains(&ha) {
        if ha < 0.06 {
            pop = 0.3;
        } else {
            pop = 0.55 + 0.45 * exp_out((ha - 0.06) / 0.35);
        }
    }
    let rx = lerp_f(old_spec.r, cur_spec.r, ms) * pop;
    let spec_sy = lerp_f(old_spec.sy, cur_spec.sy, ms);

    // ---------------- motion envelopes ----------------
    let mut hop: f64 = 0.0;
    let mut sy_anim: f64 = 1.0;
    let mut sx_anim: f64 = 1.0;
    let mut jx: f64 = 0.0;
    if !dead {
        let br = if sleeping {
            (t * 1.15).sin() * 0.035
        } else {
            (t * 2.15).sin() * 0.022
        };
        sy_anim += br;
        sx_anim -= br * 0.55;
    }
    let pa = t - fx.poke_at;
    if !dead && (0.0..POKE_SECS).contains(&pa) {
        let u = pa / POKE_SECS;
        hop -= arc(u) * 5.2;
        sy_anim += -0.14 * (-pa * 24.0).exp() + 0.09 * arc(u);
        sx_anim += 0.12 * (-pa * 24.0).exp() - 0.06 * arc(u);
        jx += (pa * 60.0).sin() * 0.5 * (-pa * 14.0).exp();
    }
    let annoyed = !dead && t < fx.annoyed_until;
    if annoyed {
        jx += (t * 47.0).sin() * 0.9;
        sy_anim *= 0.95;
    }
    let fa = t - fx.feed_at;
    let feeding = !dead && (0.0..FEED_TOTAL).contains(&fa);
    if feeding {
        if fx.feed_ok {
            if fa >= 0.5 {
                let c1 = clamp01((fa - 0.5) / 0.35);
                sy_anim -= 0.10 * (c1 * std::f64::consts::PI).sin();
                if fa > 0.9 && fa < 1.5 {
                    hop -= (fa * 12.0).sin().abs() * 1.5;
                }
            }
        } else if fa < 0.75 {
            jx += (fa * 38.0).sin() * 1.3 * clamp01(1.0 - fa / 0.75);
        }
    }
    let playing = !dead && play_is_active(fx, t);
    if playing {
        hop -= (t * 4.6 + 0.3).sin().abs() * 1.4;
        sy_anim += (t * 9.0).sin() * 0.015;
    }
    let hia = t - fx.hit_at;
    if !dead && fx.hit_ok && (0.0..0.45).contains(&hia) {
        let u = hia / 0.45;
        hop -= arc(u) * 4.6;
        sy_anim += 0.10 * arc(u) - 0.08 * (-hia * 25.0).exp();
    }
    if morphing {
        let u = clamp01(ev_age / EVOLVE_SECS);
        hop -= arc(u) * 4.0;
        sy_anim += 0.05 * (ev_age * 22.0).sin() * (1.0 - u);
    }
    if p.stage == STAGE_BABY && (0.0..0.5).contains(&ha) {
        hop -= arc(clamp01(ha / 0.5)) * 3.0;
    }

    let sy = spec_sy * sy_anim;
    let sx = sx_anim;
    let cx = cx0 + jx;
    // keep the bottom grounded for squash; jumps move the whole body up
    let cy = base_y - rx * sy + hop;
    let body = Body {
        cx,
        cy,
        r: rx,
        sx,
        sy,
        sa: old_spec.shape,
        sb: cur_spec.shape,
        da: old_spec.d,
        db: cur_spec.d,
        morph: if morphing { ms } else { 1.0 },
        wob: if dead || sleeping { 0.0 } else { 0.010 },
        t,
    };

    // ---------------- fill silhouette ----------------
    let bx0 = (cx - rx * 1.32 - 3.0).floor() as i64;
    let bx1 = (cx + rx * 1.32 + 3.0).ceil() as i64;
    let by0 = (cy - rx * 1.75 - 3.0).floor() as i64;
    let by1 = (cy + rx * 1.25 + 3.0).ceil() as i64;
    for y in by0..=by1 {
        for x in bx0..=bx1 {
            if body_inside(&body, x, y) {
                let tx = (x as f64 + 0.5 - cx) / sx;
                let ty = (y as f64 + 0.5 - cy) / sy;
                let rr = (tx * tx + ty * ty).sqrt();
                let q = if rx > 0.0 { rr / rx } else { 0.0 };
                let mut col = pal.base;
                if q > 0.80 && ty > 0.12 * rx {
                    col = pal.shade;
                }
                can_px(c, x, y, col);
            }
        }
    }
    // ---------------- outline (1 px rim) ----------------
    for y in by0..=by1 {
        for x in bx0..=bx1 {
            if body_inside(&body, x, y) {
                let edge = !body_inside(&body, x + 1, y)
                    || !body_inside(&body, x - 1, y)
                    || !body_inside(&body, x, y + 1)
                    || !body_inside(&body, x, y - 1);
                if edge {
                    can_px(c, x, y, pal.outline);
                }
            }
        }
    }
    // ---------------- glossy blood-drop highlight (small, two-tone) ----------------
    if !dead {
        let gx_c = cx - 0.37 * rx * sx;
        let gy_c = cy - 0.46 * rx * sy;
        let grx = 0.085 * rx;
        let gry = 0.17 * rx * sy;
        let gy0 = (gy_c - gry - 1.0).floor() as i64;
        let gy1 = (gy_c + gry + 1.0).ceil() as i64;
        let gx0 = (gx_c - grx - 1.0).floor() as i64;
        let gx1 = (gx_c + grx + 1.0).ceil() as i64;
        for yy in gy0..=gy1 {
            for xx in gx0..=gx1 {
                let dx = (xx as f64 + 0.5 - gx_c) / grx;
                let dy = (yy as f64 + 0.5 - gy_c) / gry;
                if dx * dx + dy * dy <= 1.0 && body_inside(&body, xx, yy) {
                    let edge = !body_inside(&body, xx + 1, yy)
                        || !body_inside(&body, xx - 1, yy)
                        || !body_inside(&body, xx, yy + 1)
                        || !body_inside(&body, xx, yy - 1);
                    if !edge {
                        can_px(c, xx, yy, pal.hi);
                    }
                }
            }
        }
        let (gx1i, gy1i) = (
            (cx - 0.40 * rx * sx).round() as i64,
            (cy - 0.54 * rx * sy).round() as i64,
        );
        if body_inside(&body, gx1i, gy1i) {
            can_px(c, gx1i, gy1i, pal.glint);
        }
        if rx >= 12.0 && body_inside(&body, gx1i, gy1i + 1) {
            can_px(c, gx1i, gy1i + 1, pal.glint);
        }
        let (sx1, sy1) = (
            (cx - 0.55 * rx * sx).round() as i64,
            (cy - 0.08 * rx * sy).round() as i64,
        );
        if body_inside(&body, sx1, sy1) {
            can_px(c, sx1, sy1, pal.glint);
        }
    }

    // ---------------- face ----------------
    let mut eye_style: u8;
    let mouth_style: u8;
    let mut tear = false;
    let mut twitch: f64 = 0.0;

    // idle pointer-follow / drift
    let (mut look_x, mut look_y) = if fx.gaze_live {
        (fx.gaze_x, fx.gaze_y)
    } else {
        (
            0.55 * (t * 0.31 + 1.2).sin() + 0.35 * (t * 0.17).sin(),
            0.30 * (t * 0.27).sin(),
        )
    };

    if dead {
        eye_style = EYE_DEAD;
        mouth_style = MOUTH_NONE;
    } else if sleeping {
        eye_style = EYE_SLEEP;
        mouth_style = MOUTH_SLEEP;
    } else if p.stage == STAGE_BABY && (0.0..0.85).contains(&ha) {
        eye_style = EYE_HAPPY;
        mouth_style = MOUTH_OPEN;
    } else if morphing && ev_age < 1.1 {
        eye_style = if ev_age < 0.5 { EYE_WIDE } else { EYE_HAPPY };
        mouth_style = MOUTH_OPEN;
    } else if playing {
        eye_style = if fx.hit_ok && (0.0..0.4).contains(&hia) {
            EYE_HAPPY
        } else {
            EYE_WIDE
        };
        mouth_style = MOUTH_OPEN;
        let (ox, oy) = play_orb_pos(t, fx.play_start);
        look_x = clamp_f((ox - (cx + 1.0)) / 22.0, -1.0, 1.0);
        look_y = clamp_f((oy - (cy - 3.0)) / 16.0, -1.0, 1.0);
    } else if feeding {
        if fx.feed_ok {
            if fa < 0.55 {
                eye_style = EYE_WIDE;
                mouth_style = MOUTH_OPEN;
                look_x = clamp_f((76.0 - cx) / 26.0, -1.0, 1.0);
                look_y = -0.8;
            } else if fa < 0.95 {
                eye_style = EYE_SQUINT;
                mouth_style = MOUTH_CHOMP;
            } else {
                eye_style = EYE_HAPPY;
                mouth_style = MOUTH_FANG;
            }
        } else {
            eye_style = EYE_FLAT;
            mouth_style = MOUTH_SAD;
        }
    } else if annoyed {
        eye_style = EYE_ANGRY;
        mouth_style = MOUTH_SAD;
    } else if (0.0..0.55).contains(&pa) {
        eye_style = if pa < 0.1 { EYE_WIDE } else { EYE_HAPPY };
        mouth_style = if pa < 0.25 { MOUTH_OPEN } else { MOUTH_FANG };
    } else if p.hunger <= 0.6 || p.joy <= 0.6 {
        eye_style = EYE_FLAT;
        mouth_style = MOUTH_SAD;
        tear = p.joy <= 0.6;
    } else if p.joy >= 3.5 && p.stage >= STAGE_CHILD {
        eye_style = EYE_TICK;
        mouth_style = MOUTH_FANG;
    } else {
        eye_style = EYE_TICK;
        mouth_style = MOUTH_SMILE;
    }
    // Curdle: the right eye twitches
    if p.stage == STAGE_ADULT && p.form == FORM_CURDLE && !dead && !sleeping {
        let tw = (t * 6.4).sin() > 0.78;
        if tw {
            twitch = 1.0;
        }
        if p.joy <= 1.0 || p.hunger <= 1.0 {
            tear = true;
        }
    }
    // Blink overrides the calm tick eyes now and then (double-blink every few seconds).
    if eye_style == EYE_TICK && !dead && !sleeping && !feeding && !playing {
        let p1 = t % 3.3;
        let p2 = t % 7.9;
        if p1 > 3.16 || p2 > 7.76 {
            eye_style = EYE_BLINK;
        }
    }

    // gaze offset in pixels, clamped to the body
    let gdx = clamp_f(look_x, -1.0, 1.0) * 0.12 * rx * sx;
    let gdy = clamp_f(look_y, -1.0, 1.0) * 0.09 * rx * sy;
    let eye_ex = cx + 0.05 * rx * sx + gdx;
    let eye_ey = cy - 0.31 * rx * sy + gdy;
    let eye_r = rx * (0.90 + 0.10 * pop);
    draw_eyes(c, eye_ex, eye_ey, eye_r, sx, sy, eye_style, twitch, t);
    let mouth_x = eye_ex + 0.02 * rx * sx;
    let mouth_y = eye_ey + 0.40 * rx * sy;
    draw_mouth(c, mouth_x, mouth_y, rx, mouth_style);
    if tear && !dead {
        let ph = fract(t * 0.5);
        let tx = (eye_ex - 0.24 * rx * sx).round() as i64;
        let ty = (eye_ey + 0.20 * rx * sy + ph * 4.0).round() as i64;
        let alpha = 1.0 - ph;
        if body_inside(&body, tx, ty) || ty <= (cy + rx * sy) as i64 {
            can_blend(c, tx, ty, TEAR, 0.55 + 0.35 * alpha);
        }
    }

    // ---------------- form-specific ornaments ----------------
    if !dead && p.stage == STAGE_ADULT && p.form == FORM_SANGUINE && ms > 0.82 {
        // crown resting on the drop's pointed tip: gold normally, pale platinum on a golden
        // Rh-null drop so it still reads against the body
        let top_d = lerp_f(old_spec.d, cur_spec.d, ms);
        let tip_y = cy - top_d * rx * sy;
        let ccx = cx.round() as i64;
        let bob = if sleeping {
            0
        } else if (t * 1.7).sin() > 0.55 {
            1
        } else {
            0
        };
        let yb = (tip_y + 0.2).round() as i64 + bob;
        let crown = if p.blood == BLOOD_RH_NULL {
            0xdfe7f2u32
        } else {
            GOLD
        };
        let crown_hi = if p.blood == BLOOD_RH_NULL {
            0xffffffu32
        } else {
            GOLD_HI
        };
        let crown_dark = if p.blood == BLOOD_RH_NULL {
            0x59647au32
        } else {
            GOLD_DARK
        };
        can_hline(c, ccx - 2, ccx + 2, yb, crown_dark);
        can_hline(c, ccx - 3, ccx + 3, yb - 1, crown);
        can_px(c, ccx - 3, yb - 1, crown_hi);
        can_px(c, ccx + 3, yb - 1, crown_hi);
        can_px(c, ccx, yb - 1, 0xff3b55);
        can_px(c, ccx - 3, yb - 2, crown_hi);
        can_px(c, ccx, yb - 2, crown_hi);
        can_px(c, ccx + 3, yb - 2, crown_hi);
    }
    if !dead && p.stage >= STAGE_CHILD && (p.form == FORM_CLOT || p.joy >= 3.5) && !sleeping {
        // rosy cheeks on the happy / chubby ones
        let yb = (eye_ey + 0.27 * rx * sy).round() as i64;
        let xl = (eye_ex - 0.52 * rx * sx).round() as i64;
        let xr = (eye_ex + 0.56 * rx * sx).round() as i64;
        if body_inside(&body, xl, yb) {
            can_px(c, xl, yb, 0xff9aa9);
        }
        if body_inside(&body, xl + 1, yb) {
            can_px(c, xl + 1, yb, 0xff9aa9);
        }
        if body_inside(&body, xr, yb) {
            can_px(c, xr, yb, 0xff9aa9);
        }
        if body_inside(&body, xr - 1, yb) {
            can_px(c, xr - 1, yb, 0xff9aa9);
        }
    }
    if !dead && p.stage == STAGE_ADULT && p.form == FORM_CURDLE {
        // hairline crack + a spot of mould
        let pts: [(f64, f64); 4] = [(-0.66, -0.16), (-0.50, -0.02), (-0.64, 0.14), (-0.48, 0.28)];
        let mut px = 0;
        let mut py = 0;
        let mut first = true;
        for pt in pts {
            let qx = (cx + pt.0 * rx * sx).round() as i64;
            let qy = (cy + pt.1 * rx * sy).round() as i64;
            if !first {
                can_line(c, px, py, qx, qy, 0x2a0a10);
            }
            px = qx;
            py = qy;
            first = false;
        }
        let mx1 = (cx + 0.42 * rx * sx).round() as i64;
        let my1 = (cy + 0.52 * rx * sy).round() as i64;
        if body_inside(&body, mx1, my1) {
            can_px(c, mx1, my1, MOULD);
        }
        if body_inside(&body, mx1 + 1, my1) {
            can_px(c, mx1 + 1, my1, MOULD);
        }
    }
    if dead {
        // two crack lines on the husk
        let pts: [(f64, f64); 4] = [(-0.30, -0.45), (-0.10, -0.20), (-0.30, 0.02), (-0.08, 0.20)];
        let mut px = 0;
        let mut py = 0;
        let mut first = true;
        for pt in pts {
            let qx = (cx + pt.0 * rx).round() as i64;
            let qy = (cy + pt.1 * rx * sy).round() as i64;
            if !first {
                can_line(c, px, py, qx, qy, 0x241a21);
            }
            px = qx;
            py = qy;
            first = false;
        }
    }
}

// ---------------------------------------------------------------------------
// orbiting loops
// ---------------------------------------------------------------------------

fn orbit_count(p: &PetState, fx: &PetFx, sleeping: bool, t: f64) -> u8 {
    if p.dead || p.stage == STAGE_EGG || sleeping {
        return 0;
    }
    let mut n = 0u8;
    if p.stage == STAGE_ADULT && p.form == FORM_SANGUINE {
        n = 1;
    }
    if hearts_shown(p.joy) >= 4 && p.stage >= STAGE_CHILD {
        n += 1;
    }
    let burst = t - fx.orbit_at;
    if (0.0..ORBIT_BURST_SECS).contains(&burst) {
        n += 2;
    }
    if play_is_active(fx, t) {
        n += 1;
    }
    let hatching = t - fx.hatch_at >= 0.0 && t - fx.hatch_at < 0.85;
    if hatching {
        n = 2;
    }
    let evolving = fx.evolve_to != 0 && t - fx.evolve_at >= 0.0 && t - fx.evolve_at < 1.6;
    if evolving {
        n = 3;
    }
    if n > 3 {
        n = 3;
    }
    n
}

fn orbit_color(k: u8) -> u32 {
    if k == 0 {
        TEAL
    } else if k == 1 {
        GOLD
    } else {
        ROSE
    }
}

fn draw_orbit_halves(c: &mut Canvas, p: &PetState, fx: &PetFx, sleeping: bool, front: bool) {
    let t = fx.t;
    let rings = orbit_count(p, fx, sleeping, t);
    if rings == 0 {
        return;
    }
    let spec = stage_spec(p.stage, p.form);
    let cy = 60.0 - spec.r * 0.80;
    let cx = 60.0;
    for k in 0..rings {
        let kk = k as f64;
        let rx = 30.0 + spec.r * 0.55 + kk * 3.5;
        let ry = 10.5 + kk * 1.6;
        let speed = if k == 0 {
            1.25
        } else if k == 1 {
            -0.95
        } else {
            0.72
        };
        let phase = t * speed + kk * 2.1 + 0.4;
        let tilt = if k == 0 {
            0.16
        } else if k == 1 {
            -0.13
        } else {
            0.05
        };
        let col = orbit_color(k);
        let steps = 120i64;
        for i in 0..steps {
            let th = (i as f64 / steps as f64) * std::f64::consts::TAU + phase;
            let is_front = th.sin() > 0.0;
            if is_front == front {
                let x = cx + rx * th.cos();
                let y = cy + ry * th.sin() + (x - cx) * tilt;
                // comet-like dashes: 3 arcs around the loop, with gaps
                let u = fract((i as f64 / steps as f64) * 3.0 + phase / std::f64::consts::TAU);
                if u < 0.72 {
                    let xi = x.round() as i64;
                    let yi = y.round() as i64;
                    if can_in(xi, yi) && (13..=66).contains(&yi) {
                        let fade = 0.35 + 0.55 * (u / 0.72);
                        can_blend(c, xi, yi, col, fade);
                        if i % 15 == 0 {
                            can_px(c, xi, yi, col_lerp(col, 0xffffff, 0.55));
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// scene effects
// ---------------------------------------------------------------------------

fn draw_heart3(c: &mut Canvas, x: i64, y: i64, col: u32, alpha: f64) {
    if alpha <= 0.02 {
        return;
    }
    can_blend(c, x, y, col, alpha);
    can_blend(c, x + 2, y, col, alpha);
    can_blend(c, x, y + 1, col, alpha);
    can_blend(c, x + 1, y + 1, col, alpha);
    can_blend(c, x + 2, y + 1, col, alpha);
    can_blend(c, x + 1, y + 2, col, alpha);
}

fn draw_hearts(c: &mut Canvas, cx: f64, cy: f64, age: f64, count: i64, seed: i64) {
    for k in 0i64..count {
        let u = age - k as f64 * 0.10;
        if (0.0..0.9).contains(&u) {
            let sway = (u * 5.0 + k as f64 * 1.3 + seed as f64).sin() * 2.2;
            let x = cx + (-7.0 + k as f64 * 8.0) + sway + if k % 2 == 0 { -4.0 } else { 5.0 };
            let y = cy - 4.0 - u * 16.0;
            let alpha = 1.0 - u / 0.9;
            let col = if k % 2 == 0 { ROSE } else { ROSE_HI };
            draw_heart3(c, x.round() as i64, y.round() as i64, col, alpha);
        }
    }
}

fn draw_sparkle(c: &mut Canvas, x: i64, y: i64, size: i64, col: u32, alpha: f64) {
    if alpha <= 0.02 {
        return;
    }
    can_blend(c, x, y, col, alpha);
    if size >= 1 {
        can_blend(c, x - 1, y, col, alpha * 0.8);
        can_blend(c, x + 1, y, col, alpha * 0.8);
        can_blend(c, x, y - 1, col, alpha * 0.8);
        can_blend(c, x, y + 1, col, alpha * 0.8);
    }
    if size >= 2 {
        can_blend(c, x - 2, y, col, alpha * 0.4);
        can_blend(c, x + 2, y, col, alpha * 0.4);
        can_blend(c, x, y - 2, col, alpha * 0.4);
        can_blend(c, x, y + 2, col, alpha * 0.4);
    }
}

fn burst_sparkles(c: &mut Canvas, cx: f64, cy: f64, age: f64, dur: f64, count: i64, seed: u64) {
    if age < 0.0 || age >= dur {
        return;
    }
    let u = age / dur;
    let out = exp_out(u);
    let alpha = (1.0 - u) * (1.0 - u);
    for k in 0i64..count {
        let ang = hash01(k as u64, seed) * std::f64::consts::TAU;
        let dist = 6.0 + 22.0 * hash01(k as u64, seed + 3);
        let x = cx + ang.cos() * (3.0 + dist * out);
        let y = cy + ang.sin() * (2.0 + dist * out) * 0.85;
        let col = if k % 4 == 0 {
            GOLD
        } else if k % 4 == 1 {
            TEAL
        } else if k % 4 == 2 {
            ROSE_HI
        } else {
            0xffffff
        };
        let size = if k % 3 == 0 { 2 } else { 1 };
        draw_sparkle(c, x.round() as i64, y.round() as i64, size, col, alpha);
    }
}

/// A two-colour sparkle burst (used for rare-hatch confetti in the blood type's colours).
#[allow(clippy::too_many_arguments)]
fn burst_sparkles_typed(
    c: &mut Canvas,
    cx: f64,
    cy: f64,
    age: f64,
    dur: f64,
    count: i64,
    seed: u64,
    ca: u32,
    cb: u32,
) {
    if age < 0.0 || age >= dur {
        return;
    }
    let u = age / dur;
    let out = exp_out(u);
    let alpha = (1.0 - u) * (1.0 - u);
    for k in 0i64..count {
        let ang = hash01(k as u64, seed) * std::f64::consts::TAU;
        let dist = 7.0 + 26.0 * hash01(k as u64, seed + 3);
        let x = cx + ang.cos() * (3.0 + dist * out);
        let y = cy + ang.sin() * (2.0 + dist * out) * 0.85;
        let col = if k % 3 == 0 {
            0xffffff
        } else if k % 3 == 1 {
            ca
        } else {
            cb
        };
        draw_sparkle(
            c,
            x.round() as i64,
            y.round() as i64,
            if k % 2 == 0 { 2 } else { 1 },
            col,
            alpha,
        );
    }
}

fn draw_morsel(c: &mut Canvas, x: f64, y: f64, alpha: f64) {
    if alpha <= 0.02 {
        return;
    }
    let xi = x.round() as i64;
    let yi = y.round() as i64;
    // a tiny blood-cell cookie: 4x4 disc, dark rim, glint
    can_blend(c, xi, yi - 1, BLOOD_OUTLINE, alpha);
    can_blend(c, xi + 1, yi - 1, BLOOD_HI, alpha);
    can_blend(c, xi - 1, yi, BLOOD_OUTLINE, alpha);
    can_blend(c, xi, yi, BLOOD, alpha);
    can_blend(c, xi + 1, yi, BLOOD, alpha);
    can_blend(c, xi + 2, yi, BLOOD_OUTLINE, alpha);
    can_blend(c, xi - 1, yi + 1, BLOOD_OUTLINE, alpha);
    can_blend(c, xi, yi + 1, BLOOD_SHADE, alpha);
    can_blend(c, xi + 1, yi + 1, BLOOD, alpha);
    can_blend(c, xi + 2, yi + 1, BLOOD_OUTLINE, alpha);
    can_blend(c, xi, yi + 2, BLOOD_OUTLINE, alpha);
    can_blend(c, xi + 1, yi + 2, BLOOD_OUTLINE, alpha);
    can_blend(c, xi, yi, 0xffd9e2, alpha);
}

fn feed_morsel_pos(fa: f64, ok: bool) -> (f64, f64, f64) {
    let tx = 60.0;
    let ty = 48.5;
    if fa < 0.0 {
        return (95.0, 18.0, 0.0);
    }
    if ok {
        if fa < FEED_FLY {
            let u = clamp01(fa / FEED_FLY);
            let x = lerp_f(95.0, tx, u);
            let y = lerf(18.0, ty, u) - 10.0 * arc(u);
            return (x, y, 1.0);
        }
        return (tx, ty, 0.0);
    }
    // refused: tosses up and bounces off to the left, tumbling down out of frame
    if fa < 0.4 {
        let u = clamp01(fa / 0.4);
        let x = lerf(95.0, tx + 5.0, u);
        let y = lerf(18.0, ty - 2.5, u) - 9.0 * arc(u);
        return (x, y, 1.0);
    }
    let u = fa - 0.4;
    let x = tx + 5.0 - u * 52.0;
    let y = ty - 2.5 - 7.5 * arc(clamp01(u / 0.5)) + u * 15.0 + u * u * 27.5;
    let alpha = clamp01(1.3 - u);
    (x, y, alpha)
}

fn lerf(a: f64, b: f64, u: f64) -> f64 {
    a + (b - a) * u
}

fn draw_play_orb(c: &mut Canvas, fx: &PetFx, t: f64) {
    if !play_is_active(fx, t) {
        return;
    }
    let (x, y) = play_orb_pos(t, fx.play_start);
    let strike = orb_in_strike(x, y);
    // last-hit impulse: the orb is knocked upward briefly
    let ha = t - fx.hit_at;
    let ox = x;
    let mut oy = y;
    if fx.hit_ok && (0.0..0.4).contains(&ha) {
        let u = ha / 0.4;
        oy -= arc(u) * 6.0;
    }
    let xi = ox.round() as i64;
    let yi = oy.round() as i64;
    // trail dots behind the orb
    let (px, py) = play_orb_pos(t - 0.13, fx.play_start);
    can_blend(c, px.round() as i64, py.round() as i64, TEAL, 0.35);
    let (px2, py2) = play_orb_pos(t - 0.26, fx.play_start);
    can_blend(c, px2.round() as i64, py2.round() as i64, TEAL, 0.18);
    if strike {
        can_glow(c, xi, yi, 10.0, 0x1c6c62, 0.55);
        // pulsing target ring for the timing cue
        let ring = if (t * 8.0).sin() > 0.0 { 4 } else { 5 };
        can_px(c, xi - ring, yi, TEAL_CORE);
        can_px(c, xi + ring, yi, TEAL_CORE);
        can_px(c, xi, yi - ring, TEAL_CORE);
        can_px(c, xi, yi + ring, TEAL_CORE);
        can_disc(c, xi, yi, 2.6, TEAL_CORE);
        can_px(c, xi, yi + 2, TEAL);
        can_px(c, xi - 1, yi + 1, TEAL_CORE);
        can_px(c, xi + 1, yi + 1, TEAL_CORE);
    } else {
        can_glow(c, xi, yi, 6.0, 0x12443f, 0.35);
        can_disc(c, xi, yi, 2.1, TEAL_DARK);
        can_px(c, xi, yi, TEAL);
        can_px(c, xi, yi - 1, TEAL);
        can_px(c, xi + 1, yi, TEAL);
    }
}

fn draw_zzz(c: &mut Canvas, cx: f64, cy: f64, t: f64) {
    for k in 0i64..3 {
        let ph = fract(t * 0.34 + k as f64 * 0.33);
        let x = cx + 9.0 + ph * 14.0 + (ph * 3.0).sin() * 1.8;
        let y = cy - 10.0 - ph * 16.0;
        let col = col_lerp(
            SCENE_BOT,
            0xd8c8ff,
            0.25 + 0.65 * (ph * std::f64::consts::PI).sin(),
        );
        font_char(c, x.round() as i64, y.round() as i64, 1, b'Z', col);
    }
}

fn draw_flashes(c: &mut Canvas, p: &PetState, fx: &PetFx, t: f64) {
    let ha = t - fx.hatch_at;
    if (0.0..0.55).contains(&ha) {
        let u = ha / 0.55;
        can_glow(c, 60, 45, 25.0 + 18.0 * u, 0xffc4d0, (1.0 - u) * 0.55);
    }
    let ev = t - fx.evolve_at;
    if fx.evolve_to > 0 && (0.0..0.8).contains(&ev) && !p.dead {
        let u = ev / 0.8;
        can_glow(c, 60, 40, 27.0 + 22.0 * u, 0xffcfd8, (1.0 - u) * 0.5);
    }
}

fn draw_scene_fx(c: &mut Canvas, p: &PetState, fx: &PetFx, sleeping: bool) {
    let t = fx.t;
    // shake for annoyed/poke-spam handled in body; puff pixels above head
    if !p.dead && t < fx.annoyed_until {
        let hx = 70;
        let hy = 30 - ((t * 10.0).sin().abs() * 2.5) as i64;
        can_blend(c, hx, hy, 0xffb3c4, 0.8);
        can_blend(c, hx + 2, hy - 1, 0xffb3c4, 0.55);
        can_blend(c, hx - 2, hy - 2, 0xffb3c4, 0.4);
    }
    // hearts: poke and feeding
    let pa = t - fx.poke_at;
    if !p.dead && (0.0..1.1).contains(&pa) {
        draw_hearts(c, 60.0, 35.0, pa, 2, 1);
    }
    let fa = t - fx.feed_at;
    if !p.dead && (0.55..1.65).contains(&fa) && fx.feed_ok {
        draw_hearts(c, 60.0, 36.0, fa - 0.55, 2, 2);
        // crumbs during the chomp
        let cu = fa - 0.5;
        if (0.0..0.35).contains(&cu) {
            for k in 0i64..4 {
                let ang = 0.4 + k as f64 * 0.52;
                let d = 2.5 + cu * 27.0;
                can_blend(
                    c,
                    (60.0 + ang.cos() * d).round() as i64,
                    (49.0 + ang.sin() * d).round() as i64,
                    BLOOD_HI,
                    1.0 - cu / 0.35,
                );
            }
        }
    }
    // feed morsel
    if !p.dead && fa >= 0.0 && fa < (if fx.feed_ok { FEED_FLY + 0.05 } else { 1.4 }) {
        let (mx, my, alpha) = feed_morsel_pos(fa, fx.feed_ok);
        draw_morsel(c, mx, my, alpha);
    }
    // hatch shards + sparkles
    let ha = t - fx.hatch_at;
    if (0.0..HATCH_SECS).contains(&ha) {
        draw_egg_shards(c, 60.0, 45.0, ha, p.blood);
        if blood_is_rare(p.blood) {
            let bp = pal_blood(p.blood);
            burst_sparkles_typed(c, 60.0, 40.0, ha, HATCH_SECS, 20, 11, bp.hi, bp.glint);
        } else {
            burst_sparkles(c, 60.0, 40.0, ha, HATCH_SECS, 12, 11);
        }
    }
    // evolution sparkles
    let ev = t - fx.evolve_at;
    if fx.evolve_to > 0 && (0.0..EVOLVE_SECS).contains(&ev) && !p.dead {
        burst_sparkles(c, 60.0, 39.0, ev, EVOLVE_SECS, 18, 23);
    }
    // play orb + hit burst + win confetti
    if !p.dead {
        draw_play_orb(c, fx, t);
        let hia = t - fx.hit_at;
        if fx.hit_ok && (0.0..0.5).contains(&hia) {
            let (ox, oy) = play_orb_pos(fx.hit_at, fx.play_start);
            burst_sparkles(c, ox, oy - 2.5, hia, 0.5, 9, 31);
        }
        let we = t - fx.play_end;
        if fx.play_win && fx.play_end >= 0.0 && (0.0..1.0).contains(&we) {
            burst_sparkles(c, 60.0, 38.0, we, 1.0, 16, 37);
        }
    }
    // cleaning sparkles over the cleaned slots
    let ca = t - fx.clean_at;
    if (0.0..CLEAN_SECS).contains(&ca) && fx.clean_had > 0 {
        let n = if fx.clean_had > 3 { 3 } else { fx.clean_had };
        for i in 0..n {
            let sx = poop_slot_x(i) as f64 + 2.0;
            let ph = clamp01(ca / CLEAN_SECS);
            for k in 0i64..3 {
                let yy = 57.0 - ph * (10.0 + k as f64 * 3.5);
                let xx = sx + (ph * 7.0 + k as f64 * 1.7 + i as f64).sin() * 3.0;
                draw_sparkle(
                    c,
                    xx.round() as i64,
                    yy.round() as i64,
                    if k == 0 { 2 } else { 1 },
                    if k % 2 == 0 { TEAL } else { GOLD },
                    (1.0 - ph) * 0.95,
                );
            }
        }
    }
    // sleep Zzz
    if sleeping && !p.dead {
        draw_zzz(c, 60.0, 31.0, t);
    }
    // dried-out husk: a thin wisp drifting up
    if p.dead {
        let ph = fract(t * 0.4);
        let x = 60 + (ph * 6.0 + t).sin() as i64;
        let y = 37 - (ph * 15.0) as i64;
        can_blend(c, x, y, SMOKE, (1.0 - ph) * 0.55);
        can_blend(c, x + 1, y - 3, SMOKE, (1.0 - ph) * 0.35);
    }
}

fn draw_toast_text(c: &mut Canvas, p: &PetState, fx: &PetFx, sleeping: bool) {
    let t = fx.t;
    if !p.dead && play_is_active(fx, t) {
        let s = format!("HITS {}/3", fx.play_hits);
        let w = font_width(&s, 1);
        let x = (120 - w) / 2;
        font_draw_shadow(c, x, 14, 1, &s, TOAST_TEAL, TOAST_SHADOW);
        return;
    }
    let age = t - fx.toast_at;
    if !fx.toast.is_empty() && (0.0..TOAST_SECS).contains(&age) {
        let w = font_width(&fx.toast, 1);
        let x = (120 - w) / 2;
        let mut col = TOAST_TEXT;
        if fx.toast_kind == 1 {
            col = TOAST_GOLD;
        } else if fx.toast_kind == 2 {
            col = TOAST_TEAL;
        } else if fx.toast_kind == 3 {
            col = TOAST_RED;
        }
        if age > TOAST_SECS - 0.5 && (age * 14.0) as i64 % 2 == 0 {
            // shimmer out: draw dimmer
            col = col_lerp(SCENE_TOP, col, 0.45);
        }
        font_draw_shadow(c, x, 14, 1, &fx.toast, col, TOAST_SHADOW);
        let _ = sleeping;
    }
}

// ---------------------------------------------------------------------------
// frame
// ---------------------------------------------------------------------------

/// Renders one complete 120x80 dropet frame.
pub fn render_frame(c: &mut Canvas, p: &PetState, fx: &PetFx, sleeping: bool) {
    let t = fx.t;
    can_clear(c, INK);
    draw_bg(c, sleeping, t);
    draw_floor(c, sleeping);
    // candle + poops sit on the ledge behind the pet
    draw_candle(c, sleeping, t);
    if p.stage != STAGE_EGG && !p.dead {
        draw_poops(c, p.poops, sleeping, t);
    }
    draw_orbit_halves(c, p, fx, sleeping, false);
    draw_shadow(c, p, fx, sleeping, t);
    draw_pet(c, p, fx, sleeping);
    draw_scene_fx(c, p, fx, sleeping);
    draw_orbit_halves(c, p, fx, sleeping, true);
    draw_flashes(c, p, fx, t);
    draw_toast_text(c, p, fx, sleeping);
    draw_bar(c, p, fx, sleeping, t);
    draw_hud(c, p, fx, sleeping, t);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::png::decode_png_rgb;

    fn count_color(c: &Canvas, col: u32) -> u64 {
        c.px.iter().filter(|&&p| p == col).count() as u64
    }

    #[test]
    fn shapes_match_drop_logo_proportions() {
        let spec = stage_spec(STAGE_ADULT, FORM_SANGUINE);
        assert!(spec.shape == SHAPE_DROP && spec.d > 1.5);
        assert!((shape_profile(SHAPE_DROP, 0.0, 1.58) - 1.0).abs() < 0.001);
        assert!((shape_profile(SHAPE_DROP, std::f64::consts::PI * 0.5, 1.58) - 1.0).abs() < 0.001);
        assert!((shape_profile(SHAPE_DROP, -std::f64::consts::PI * 0.5, 1.58) - 1.58).abs() < 0.01);
        for k in 1..12 {
            let a = -std::f64::consts::PI * 0.5 + k as f64 * 0.11;
            assert!(
                (shape_profile(SHAPE_DROP, a, 1.58)
                    - shape_profile(SHAPE_DROP, std::f64::consts::PI - a, 1.58))
                .abs()
                    < 0.0001
            );
        }
    }

    #[test]
    fn blood_palettes_are_distinct_and_render() {
        for i in 0..BLOOD_COUNT {
            let pal = pal_blood(i);
            for j in 0..i {
                let o = pal_blood(j);
                assert!(o.base != pal.base && o.hi != pal.hi && o.shade != pal.shade);
            }
        }
        assert_eq!(pal_blood(BLOOD_O_POS).base, BLOOD);
        assert_eq!(pal_blood(BLOOD_BOMBAY).base, 0x10a878);
        assert_eq!(pal_blood(BLOOD_VEL).base, 0xd93a8c);
        assert_eq!(pal_blood(BLOOD_RH_NULL).base, 0xe8a51c);
    }

    #[test]
    fn renders_all_stages_forms_and_dead() {
        let now = 1000i64;
        let mut c = can_new();
        let egg = pet_new(now, 1);
        render_frame(&mut c, &egg, &fx_at(0.4), false);
        assert!(count_color(&c, BLOOD) > 120);
        let forms = [
            FORM_NONE,
            FORM_NONE,
            FORM_NONE,
            FORM_SANGUINE,
            FORM_CLOT,
            FORM_CURDLE,
        ];
        let stages = [
            STAGE_BABY,
            STAGE_CHILD,
            STAGE_TEEN,
            STAGE_ADULT,
            STAGE_ADULT,
            STAGE_ADULT,
        ];
        let mut prev = None;
        for i in 0..6 {
            let mut p = pet_new(now, 1);
            p.stage = stages[i];
            p.form = forms[i];
            p.hunger = 3.0;
            p.joy = 3.0;
            let fx = PetFx {
                t: 1.7,
                progress: 0.6,
                ..PetFx::default()
            };
            render_frame(&mut c, &p, &fx, false);
            let pal = pal_for(p.stage, p.form, p.blood);
            assert!(count_color(&c, pal.base) > 80);
            if let Some(prev) = prev {
                assert_ne!(prev, c.px);
            }
            prev = Some(c.px.clone());
        }
        // sleeping Zzz changes with time
        let mut p = pet_new(now, 2);
        p.stage = STAGE_TEEN;
        render_frame(
            &mut c,
            &p,
            &PetFx {
                t: 2.0,
                progress: 0.3,
                ..Default::default()
            },
            true,
        );
        let sleep_hash = c.px.clone();
        render_frame(
            &mut c,
            &p,
            &PetFx {
                t: 3.1,
                progress: 0.3,
                ..Default::default()
            },
            true,
        );
        assert_ne!(sleep_hash, c.px);
        // dead husk has no classic crimson
        let mut pd = pet_new(now, 3);
        pd.stage = STAGE_ADULT;
        pd.form = FORM_SANGUINE;
        pd.dead = true;
        pd.hunger = 0.0;
        pd.joy = 0.0;
        render_frame(&mut c, &pd, &fx_at(2.0), false);
        assert!(count_color(&c, 0x5a4a55) > 20);
        assert_eq!(count_color(&c, BLOOD), 0);
    }

    #[test]
    fn buttons_and_orb_helper() {
        assert_eq!(button_x(ACT_FEED), 4);
        assert_eq!(button_x(ACT_PLAY), 32);
        assert_eq!(button_x(ACT_POKE), 60);
        assert_eq!(button_x(ACT_CLEAN), 88);
        assert_eq!(button_hit(10.0, 72.0), ACT_FEED);
        assert_eq!(button_hit(40.0, 72.0), ACT_PLAY);
        assert_eq!(button_hit(70.0, 72.0), ACT_POKE);
        assert_eq!(button_hit(100.0, 72.0), ACT_CLEAN);
        assert_eq!(button_hit(10.0, 10.0), ACT_NONE);
        assert_eq!(button_hit(31.0, 72.0), ACT_NONE);
        let (x, y) = play_orb_pos(10.75, 10.0);
        assert!(orb_in_strike(x, y));
        let (x, y) = play_orb_pos(10.0, 10.0);
        assert!(!orb_in_strike(x, y));
    }

    #[test]
    fn matches_blood_golden_frames_pixel_for_pixel() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
        let mut checked = 0usize;
        for name in GOLDEN_TIMES {
            let at: f64 = name.parse().unwrap();
            let file = format!("t_{}.png", format!("{:05.2}", at).replace('.', "_"));
            let bytes = std::fs::read(dir.join(&file)).unwrap_or_else(|e| panic!("{file}: {e}"));
            let (w, h, expect) = decode_png_rgb(&bytes).unwrap();
            assert_eq!((w, h), (W as u32, H as u32));
            let (p, fx, sleeping) = dropet_core::demo::demo_view(at);
            let mut c = can_new();
            render_frame(&mut c, &p, &fx, sleeping);
            let got = crate::png::canvas_rgb(&c, 1);
            if got != expect {
                let idx = got.iter().zip(&expect).position(|(a, b)| a != b).unwrap();
                panic!(
                    "pixel mismatch in {file} at byte {idx} (pixel {}) got {:#08x} want {:#08x}",
                    idx / 3,
                    u32::from_be_bytes([0, got[idx], got[idx + 1], got[idx + 2]]),
                    u32::from_be_bytes([0, expect[idx], expect[idx + 1], expect[idx + 2]])
                );
            }
            checked += 1;
        }
        for &(file, at, blood) in GOLDEN_BLOOD {
            let bytes = std::fs::read(dir.join(format!("{file}.png"))).unwrap();
            let (_, _, expect) = decode_png_rgb(&bytes).unwrap();
            let (p, fx, sleeping) = dropet_core::demo::demo_view_blood(at, blood);
            let mut c = can_new();
            render_frame(&mut c, &p, &fx, sleeping);
            let got = crate::png::canvas_rgb(&c, 1);
            assert_eq!(got, expect, "mismatch in {file}");
            checked += 1;
        }
        assert!(checked >= 55);
        // One upscaled frame checks nearest-neighbor output against the reference PNG.
        let bytes = std::fs::read(dir.join("scale2_rhnull_hatch.png")).unwrap();
        let (w, h, expect) = decode_png_rgb(&bytes).unwrap();
        assert_eq!((w, h), ((W * 2) as u32, (H * 2) as u32));
        let (p, fx, sleeping) = dropet_core::demo::demo_view_blood(2.9, BLOOD_RH_NULL);
        let mut c = can_new();
        render_frame(&mut c, &p, &fx, sleeping);
        assert_eq!(crate::png::canvas_rgb(&c, 2), expect);
    }

    const GOLDEN_TIMES: &[&str] = &[
        "0.40", "1.20", "1.80", "2.30", "2.58", "2.75", "3.50", "4.20", "5.20", "5.90", "6.80",
        "7.60", "8.20", "9.20", "10.50", "11.80", "12.50", "13.30", "14.10", "14.75", "15.40",
        "15.85", "16.20", "16.80", "17.80", "18.50", "19.70", "20.60", "21.80", "22.70", "23.60",
        "24.20", "25.00", "26.30", "27.90", "29.00", "30.50", "31.80", "32.30", "33.00", "34.00",
        "35.00", "36.20", "37.20", "38.50", "40.00", "41.50", "42.70", "43.00", "44.50", "46.00",
    ];

    const GOLDEN_BLOOD: &[(&str, f64, u8)] = &[
        ("bombay_hatch", 2.9, BLOOD_BOMBAY),
        ("bombay_baby", 5.7, BLOOD_BOMBAY),
        ("vel_teen", 17.7, BLOOD_VEL),
        ("rhnull_sanguine", 25.0, BLOOD_RH_NULL),
        ("rhnull_curdle", 39.0, BLOOD_RH_NULL),
        ("abpos_teen", 17.7, BLOOD_AB_POS),
        ("abneg_teen", 17.7, BLOOD_AB_NEG),
        ("apos_egg", 1.9, BLOOD_A_POS),
    ];
}
