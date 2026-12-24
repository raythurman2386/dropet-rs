//! Scripted 48 s showcase timeline for `dropet --demo` / `--shot` and the web demo reel.
//! One loop: egg cracks and hatches -> baby pokes/feeds -> child plays and cleans -> teen
//! grows into each adult form in turn (SANGUINE, CLOT, CURDLE) -> the drop falls asleep.
//! Demo mode never touches a save file.

use crate::blood::*;
use crate::fx::*;
use crate::pet::*;
use crate::rt::*;

pub const DEMO_PERIOD: f64 = 48.0;

/// The demo showcases a different blood type on each 48 s loop, walking the table in order:
/// O+, A+, B+, AB+, O-, A-, B-, AB-, then the rare Bombay, Vel-negative and Rh-null cycles.
fn demo_blood_for_cycle(cycle: i64) -> u8 {
    let n = BLOOD_COUNT as i64;
    let k = cycle % n;
    let idx = if k < 0 { k + n } else { k };
    idx as u8
}

fn demo_pet(base: f64, forced_blood: u8) -> PetState {
    let mut p = pet_new(base as i64, 1);
    p.hunger = 4.0;
    p.joy = 4.0;
    p.blood = if forced_blood < BLOOD_COUNT {
        forced_blood
    } else {
        demo_blood_for_cycle((base / DEMO_PERIOD).floor() as i64)
    };
    p
}

fn demo_toast(fx: &mut PetFx, text: &str, kind: u8, t: f64, at: f64) {
    if t >= at && t < at + TOAST_SECS {
        fx.toast = text.to_string();
        fx.toast_at = fx.t - (t - at);
        fx.toast_kind = kind;
    }
}

/// Returns `(pet, fx, sleeping)` for a given timeline position. `at` may exceed the period.
pub fn demo_view(at: f64) -> (PetState, PetFx, bool) {
    demo_view_blood(at, BLOOD_UNKNOWN)
}

/// Like `demo_view`, but forces one blood type (CLI `--blood`); the hatch toast, palette and
/// confetti all follow it.
pub fn demo_view_blood(at: f64, forced_blood: u8) -> (PetState, PetFx, bool) {
    let base = (at / DEMO_PERIOD).floor() * DEMO_PERIOD;
    let t = at - base;
    let mut p = demo_pet(base, forced_blood);
    let mut fx = PetFx {
        t: at,
        ..PetFx::default()
    };
    let sleeping = t >= 42.5;

    if t < 2.5 {
        // ---- EGG: three pokes crack the shell; the third hatches (stage flips at 2.5) ----
        p.stage = STAGE_EGG;
        let pokes = if t >= 1.70 {
            2u64
        } else if t >= 0.90 {
            1u64
        } else {
            0u64
        };
        p.egg_pokes = pokes;
        fx.progress = (pokes as f64 + 0.08) / 3.0;
        if pokes == 2 {
            fx.poke_at = base + 1.70;
        } else if pokes == 1 {
            fx.poke_at = base + 0.90;
        }
        return (p, fx, false);
    }

    if t < 8.0 {
        // ---- BABY: hatch pop, a poke, a meal, another poke; evolves at 8.0 ----
        p.stage = STAGE_BABY;
        p.hunger = 3.4;
        p.joy = 3.8;
        p.bond = 12;
        fx.hatch_at = base + 2.5;
        fx.progress = 0.15 + 0.10 * (t - 2.5);
        if t >= 4.0 {
            fx.poke_at = base + 4.0;
        }
        if (5.0..5.0 + FEED_TOTAL).contains(&t) {
            fx.feed_at = base + 5.0;
            fx.feed_ok = true;
            fx.progress = 0.35;
        }
        demo_toast(
            &mut fx,
            &hatch_toast_text(p.blood),
            hatch_toast_kind(p.blood),
            t,
            2.5,
        );
        demo_toast(&mut fx, "SQUEAK", 0, t, 4.0);
        demo_toast(&mut fx, "YUM!", 1, t, 5.05);
        if t >= 6.6 {
            fx.poke_at = base + 6.6;
        }
        if t >= 5.5 {
            fx.orbit_at = base + 5.5;
        }
        if t >= 7.4 {
            fx.orbit_at = base + 6.6;
        }
        return (p, fx, false);
    }

    if t < 16.0 {
        // ---- CHILD: feeds, plays the orb game (3 hits), cleans, evolves at 16.0 ----
        p.stage = STAGE_CHILD;
        p.hunger = 3.6;
        p.joy = 3.6;
        p.bond = 36;
        fx.progress = 0.35;
        if t < 16.0 - EVOLVE_SECS {
            fx.toast = String::new();
        }
        if t >= 9.0 {
            fx.poke_at = base + 9.0;
        }
        if (10.2..10.2 + FEED_TOTAL).contains(&t) {
            fx.feed_at = base + 10.2;
            fx.feed_ok = true;
        }
        if t >= 11.6 {
            fx.poke_at = base + 11.6;
        }
        demo_toast(&mut fx, "SQUEAK", 0, t, 9.0);
        demo_toast(&mut fx, "YUM!", 1, t, 10.25);
        demo_toast(&mut fx, "HUGS!", 0, t, 11.6);
        if (12.0..15.3).contains(&t) {
            fx.play_start = base + 12.0;
            fx.play_end = base + 15.3;
            fx.play_hits = if t >= 14.6 {
                3
            } else if t >= 13.8 {
                2
            } else if t >= 13.0 {
                1
            } else {
                0
            };
            if t >= 14.6 {
                fx.hit_at = base + 14.6;
                fx.hit_ok = true;
            } else if t >= 13.8 {
                fx.hit_at = base + 13.8;
                fx.hit_ok = true;
            } else if t >= 13.0 {
                fx.hit_at = base + 13.0;
                fx.hit_ok = true;
            }
            if t >= 14.6 {
                fx.play_win = true;
                fx.orbit_at = base + 14.6;
                fx.progress = 0.55;
            }
            // one poop on the ledge before the wash
            p.poops = 1;
        } else if (15.3..15.7).contains(&t) {
            fx.play_start = base + 12.0;
            fx.play_end = base + 15.3;
            fx.play_hits = 3;
            fx.play_win = true;
            fx.orbit_at = base + 14.6;
            fx.progress = 0.55;
            p.poops = 1;
        } else if (15.7..16.0).contains(&t) {
            fx.clean_at = base + 15.7;
            fx.clean_had = 1;
            fx.orbit_at = base + 14.6;
            fx.progress = 0.62;
            p.poops = 0;
        }
        demo_toast(&mut fx, "WHEE!", 2, t, 15.3);
        demo_toast(&mut fx, "SPARKLE!", 2, t, 15.72);
        if t >= 16.0 - EVOLVE_SECS {
            fx.evolve_at = base + 16.0;
            fx.evolve_from = STAGE_CHILD;
            fx.evolve_to = STAGE_TEEN;
            fx.progress = 0.62 + 0.38 * clamp01((t - 14.5) / 1.5);
        }
        demo_toast(&mut fx, "GREW UP!", 1, t, 16.0);
        return (p, fx, false);
    }

    if t < 24.0 {
        // ---- TEEN: taller drop; second evolution into the adult at 24.0 ----
        p.stage = STAGE_TEEN;
        p.hunger = 3.8;
        p.joy = 4.0;
        p.bond = 80;
        fx.progress = 0.80 + 0.14 * clamp01((t - 16.0) / 8.0);
        if t >= 18.2 {
            fx.poke_at = base + 18.2;
        }
        demo_toast(&mut fx, "SQUEAK", 0, t, 18.2);
        if (19.4..19.4 + FEED_TOTAL).contains(&t) {
            fx.feed_at = base + 19.4;
            fx.feed_ok = true;
        }
        demo_toast(&mut fx, "YUM!", 1, t, 19.45);
        if t >= 20.4 {
            fx.orbit_at = base + 20.4;
        }
        if t >= 21.6 {
            fx.poke_at = base + 21.6;
        }
        demo_toast(&mut fx, "HUGS!", 0, t, 21.6);
        if t >= 24.0 - EVOLVE_SECS {
            fx.evolve_at = base + 24.0;
            fx.evolve_from = STAGE_TEEN;
            fx.evolve_to = STAGE_ADULT;
            fx.progress = 0.92 + 0.08 * clamp01((t - 22.5) / 1.5);
        }
        demo_toast(&mut fx, "SANGUINE!", 1, t, 24.0);
        return (p, fx, false);
    }

    if t < 32.0 {
        // ---- ADULT: SANGUINE (good care) ----
        p.stage = STAGE_ADULT;
        p.form = FORM_SANGUINE;
        p.hunger = 4.0;
        p.joy = 4.0;
        p.bond = 120;
        p.mistakes = 0;
        fx.progress = 1.0;
        if (24.0..24.0 + EVOLVE_SECS).contains(&t) {
            fx.evolve_at = base + 24.0;
            fx.evolve_from = STAGE_TEEN;
            fx.evolve_to = STAGE_ADULT;
        }
        demo_toast(&mut fx, "SANGUINE!", 1, t, 24.0);
        let poke_t = if t >= 28.0 { 28.0 } else { 26.0 };
        if t >= 26.0 {
            fx.poke_at = base + poke_t;
        }
        demo_toast(&mut fx, "SQUEAK", 0, t, 26.0);
        demo_toast(&mut fx, "ROYALTY", 1, t, 28.2);
        if t >= 28.0 {
            fx.orbit_at = base + 28.0;
        }
        if t >= 32.0 - EVOLVE_SECS {
            fx.evolve_at = base + 32.0;
            fx.evolve_from = STAGE_TEEN;
            fx.evolve_to = STAGE_ADULT;
        }
        demo_toast(&mut fx, "CLOT!", 1, t, 32.0);
        return (p, fx, false);
    }

    if t < 37.0 {
        // ---- ADULT: CLOT (normal care) ----
        p.stage = STAGE_ADULT;
        p.form = FORM_CLOT;
        p.hunger = 3.6;
        p.joy = 3.8;
        p.bond = 110;
        p.mistakes = 2;
        fx.progress = 1.0;
        if t < 32.0 + EVOLVE_SECS {
            fx.evolve_at = base + 32.0;
            fx.evolve_from = STAGE_TEEN;
            fx.evolve_to = STAGE_ADULT;
        }
        demo_toast(&mut fx, "CLOT!", 1, t, 32.0);
        if t >= 33.6 {
            fx.poke_at = base + 33.6;
        }
        demo_toast(&mut fx, "SQUISH", 0, t, 33.6);
        if (34.4..34.4 + FEED_TOTAL).contains(&t) {
            fx.feed_at = base + 34.4;
            fx.feed_ok = true;
        }
        demo_toast(&mut fx, "YUM!", 1, t, 34.45);
        if t >= 35.2 {
            fx.orbit_at = base + 35.2;
        }
        if t >= 37.0 - EVOLVE_SECS {
            fx.evolve_at = base + 37.0;
            fx.evolve_from = STAGE_TEEN;
            fx.evolve_to = STAGE_ADULT;
        }
        demo_toast(&mut fx, "CURDLE...", 3, t, 37.0);
        return (p, fx, false);
    }

    if t < 42.5 {
        // ---- ADULT: CURDLE (poor care) ----
        p.stage = STAGE_ADULT;
        p.form = FORM_CURDLE;
        p.hunger = 1.2;
        p.joy = 0.9;
        p.bond = 70;
        p.mistakes = 6;
        fx.progress = 1.0;
        if t < 37.0 + EVOLVE_SECS {
            fx.evolve_at = base + 37.0;
            fx.evolve_from = STAGE_TEEN;
            fx.evolve_to = STAGE_ADULT;
        }
        demo_toast(&mut fx, "CURDLE...", 3, t, 37.0);
        if t >= 39.8 {
            fx.poke_at = base + 39.8;
        }
        demo_toast(&mut fx, "MRRP", 3, t, 39.8);
        if t >= 40.6 {
            fx.orbit_at = base + 40.6;
        }
        return (p, fx, false);
    }

    // ---- SLEEP (23:00-07:00, Zzz) ----
    p.stage = STAGE_ADULT;
    p.form = FORM_SANGUINE;
    p.hunger = 3.0;
    p.joy = 3.2;
    p.bond = 120;
    fx.progress = 1.0;
    // fade to sleep: one last orbit before lights out
    if t < 43.2 {
        fx.orbit_at = base + 42.9;
    }
    (p, fx, sleeping)
}

/// Cycle index of the first occurrence of a scripted event after `from_at` and at or before
/// `to_at` (one demo period later counts as the next cycle), or -1 when the window misses it.
fn demo_event_cycle(ev: f64, from_at: f64, to_at: f64) -> i64 {
    if to_at <= from_at {
        return -1;
    }
    let n = ((from_at - ev) / DEMO_PERIOD).floor() as i64 + 1;
    let occ = ev + n as f64 * DEMO_PERIOD;
    if occ <= to_at {
        n
    } else {
        -1
    }
}

fn demo_crossed(ev: f64, from_at: f64, to_at: f64) -> bool {
    demo_event_cycle(ev, from_at, to_at) >= 0
}

/// Sound-effect bits for scripted demo events in the half-open window `(from_at, to_at]`.
pub fn demo_sfx_between(from_at: f64, to_at: f64) -> u32 {
    demo_sfx_between_blood(from_at, to_at, BLOOD_UNKNOWN)
}

/// Like `demo_sfx_between`, with an optional forced blood type.
pub fn demo_sfx_between_blood(from_at: f64, to_at: f64, forced_blood: u8) -> u32 {
    if to_at <= from_at {
        return 0;
    }
    let mut bits = 0u32;
    let hc = demo_event_cycle(2.5, from_at, to_at);
    if hc >= 0 {
        bits |= SFX_HATCH;
        let hb = if forced_blood < BLOOD_COUNT {
            forced_blood
        } else {
            demo_blood_for_cycle(hc)
        };
        if blood_is_rare(hb) {
            bits |= SFX_RARE;
        }
    }
    if demo_crossed(4.0, from_at, to_at) {
        bits |= SFX_POKE;
    }
    if demo_crossed(5.0, from_at, to_at) {
        bits |= SFX_FEED;
    }
    if demo_crossed(6.6, from_at, to_at) {
        bits |= SFX_POKE;
    }
    if demo_crossed(9.0, from_at, to_at) {
        bits |= SFX_POKE;
    }
    if demo_crossed(11.6, from_at, to_at) {
        bits |= SFX_POKE;
    }
    if demo_crossed(12.0, from_at, to_at) {
        bits |= SFX_PLAY;
    }
    if demo_crossed(13.0, from_at, to_at) {
        bits |= SFX_HIT;
    }
    if demo_crossed(13.8, from_at, to_at) {
        bits |= SFX_HIT;
    }
    if demo_crossed(14.6, from_at, to_at) {
        bits |= SFX_HIT | SFX_WIN;
    }
    if demo_crossed(15.7, from_at, to_at) {
        bits |= SFX_WASH;
    }
    if demo_crossed(16.0, from_at, to_at) {
        bits |= SFX_EVOLVE;
    }
    if demo_crossed(18.2, from_at, to_at) {
        bits |= SFX_POKE;
    }
    if demo_crossed(19.4, from_at, to_at) {
        bits |= SFX_FEED;
    }
    if demo_crossed(21.6, from_at, to_at) {
        bits |= SFX_POKE;
    }
    if demo_crossed(24.0, from_at, to_at) {
        bits |= SFX_EVOLVE;
    }
    if demo_crossed(26.0, from_at, to_at) {
        bits |= SFX_POKE;
    }
    if demo_crossed(28.0, from_at, to_at) {
        bits |= SFX_POKE;
    }
    if demo_crossed(32.0, from_at, to_at) {
        bits |= SFX_EVOLVE;
    }
    if demo_crossed(33.6, from_at, to_at) {
        bits |= SFX_POKE;
    }
    if demo_crossed(34.4, from_at, to_at) {
        bits |= SFX_FEED;
    }
    if demo_crossed(37.0, from_at, to_at) {
        bits |= SFX_EVOLVE;
    }
    if demo_crossed(39.8, from_at, to_at) {
        bits |= SFX_POKE;
    }
    if demo_crossed(42.5, from_at, to_at) {
        bits |= SFX_SLEEP;
    }
    bits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeline_walks_every_stage_and_adult_form() {
        let (e, _, s0) = demo_view(0.5);
        assert!(e.stage == STAGE_EGG && e.egg_pokes == 0 && !s0);
        let (e1, _, _) = demo_view(1.0);
        assert!(e1.stage == STAGE_EGG && e1.egg_pokes == 1);
        let (b, fxb, _) = demo_view(3.0);
        assert!(b.stage == STAGE_BABY && fxb.hatch_at == 2.5);
        let (c, fxc, _) = demo_view(14.0);
        assert!(c.stage == STAGE_CHILD && fxc.play_start == 12.0 && fxc.play_hits == 2);
        let (c0, fxc0, _) = demo_view(12.5);
        assert!(c0.stage == STAGE_CHILD && fxc0.play_hits == 0);
        let (c2, _, _) = demo_view(15.75);
        assert!(c2.stage == STAGE_CHILD && c2.poops == 0);
        let (t, _, _) = demo_view(17.0);
        assert_eq!(t.stage, STAGE_TEEN);
        let (a, fxa, _) = demo_view(25.0);
        assert!(a.stage == STAGE_ADULT && a.form == FORM_SANGUINE && fxa.progress == 1.0);
        let (cl, _, _) = demo_view(33.0);
        assert!(cl.stage == STAGE_ADULT && cl.form == FORM_CLOT);
        let (cu, _, _) = demo_view(38.0);
        assert!(cu.stage == STAGE_ADULT && cu.form == FORM_CURDLE && cu.mistakes == 6);
        let (sl, _, s1) = demo_view(45.0);
        assert!(sl.stage == STAGE_ADULT && s1);
        let (l0, _, _) = demo_view(0.5 + DEMO_PERIOD);
        assert!(l0.stage == STAGE_EGG && l0.egg_pokes == 0);
    }

    #[test]
    fn blood_rotation_and_sound_windows() {
        let (p0, _, _) = demo_view(3.0);
        assert!(p0.stage == STAGE_BABY && p0.blood == BLOOD_O_POS);
        let (p1, f1, _) = demo_view(DEMO_PERIOD + 3.0);
        assert!(p1.blood == BLOOD_A_POS && f1.toast == "A+ HATCHED!" && f1.toast_kind == 0);
        let (p2, _, _) = demo_view(2.0 * DEMO_PERIOD + 3.0);
        assert_eq!(p2.blood, BLOOD_B_POS);
        let (p8, f8, _) = demo_view(8.0 * DEMO_PERIOD + 3.0);
        assert!(p8.blood == BLOOD_BOMBAY && blood_is_rare(p8.blood));
        assert!(f8.toast == "RARE BOMBAY!" && f8.toast_kind == 1);
        let (p10, _, _) = demo_view(10.0 * DEMO_PERIOD + 3.0);
        assert_eq!(p10.blood, BLOOD_RH_NULL);
        let (p11, _, _) = demo_view(11.0 * DEMO_PERIOD + 3.0);
        assert_eq!(p11.blood, BLOOD_O_POS);

        assert_eq!(demo_sfx_between(2.4, 2.6), SFX_HATCH);
        assert_eq!(demo_sfx_between(2.6, 3.0), 0);
        assert_eq!(demo_sfx_between(2.4, 5.1), SFX_HATCH | SFX_POKE | SFX_FEED);
        assert_eq!(
            demo_sfx_between(8.0 * DEMO_PERIOD + 2.4, 8.0 * DEMO_PERIOD + 2.6),
            SFX_HATCH | SFX_RARE
        );
        assert_eq!(demo_sfx_between(4.9, 5.1), SFX_FEED);
        assert_eq!(demo_sfx_between(11.9, 12.1), SFX_PLAY);
        assert_eq!(demo_sfx_between(14.5, 14.7), SFX_HIT | SFX_WIN);
        assert_eq!(demo_sfx_between(15.6, 15.8), SFX_WASH);
        assert_eq!(demo_sfx_between(23.9, 24.1), SFX_EVOLVE);
        assert_eq!(demo_sfx_between(42.4, 42.6), SFX_SLEEP);
        assert_eq!(demo_sfx_between(47.9, 48.1), 0);
        assert_eq!(demo_sfx_between(50.4, 50.6), SFX_HATCH);
        assert_eq!(demo_sfx_between(5.0, 5.0), 0);
        assert_eq!(demo_sfx_between(6.0, 5.0), 0);

        let (pf, ff, _) = demo_view_blood(2.9, BLOOD_RH_NULL);
        assert!(pf.blood == BLOOD_RH_NULL && ff.toast == "RARE RH-NULL!" && ff.toast_kind == 1);
        let (pn, fnt, _) = demo_view_blood(2.9, BLOOD_B_POS);
        assert!(pn.blood == BLOOD_B_POS && fnt.toast == "B+ HATCHED!" && fnt.toast_kind == 0);
        assert_eq!(
            demo_sfx_between_blood(2.4, 2.6, BLOOD_RH_NULL),
            SFX_HATCH | SFX_RARE
        );
        assert_eq!(demo_sfx_between_blood(2.4, 2.6, BLOOD_O_POS), SFX_HATCH);
    }
}
