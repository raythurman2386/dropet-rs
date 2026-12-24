//! Shared pet runtime: turns wall-time ticks and player inputs (feed / play / poke / wash)
//! into `PetState` transitions plus `PetFx` animation anchors, toasts and sound-effect bits.
//! Every host drives this same object, so behaviour is identical everywhere.

use crate::blood::*;
use crate::fx::*;
use crate::pet::*;

// ---- sound-effect event bits (rt_take_sfx) -------------------------------------------------
pub const SFX_HATCH: u32 = 1;
pub const SFX_RARE: u32 = 2;
pub const SFX_FEED: u32 = 4;
pub const SFX_REFUSE: u32 = 8;
pub const SFX_POKE: u32 = 16;
pub const SFX_ANNOY: u32 = 32;
pub const SFX_WASH: u32 = 64;
pub const SFX_PLAY: u32 = 128;
pub const SFX_HIT: u32 = 256;
pub const SFX_WIN: u32 = 512;
pub const SFX_MISS: u32 = 1024;
pub const SFX_EVOLVE: u32 = 2048;
pub const SFX_NEW_EGG: u32 = 4096;
pub const SFX_SLEEP: u32 = 8192;
pub const SFX_WAKE: u32 = 16384;
pub const SFX_DEATH: u32 = 32768;

#[derive(Clone, Debug)]
pub struct Runtime {
    pub pet: PetState,
    pub fx: PetFx,
    pub t: f64,
    pub sleeping: bool,
    pub sleeping_prev: bool,
    pub last_poke: f64,
    pub last_poke_bond: f64,
    pub poke_streak: i64,
    pub feed_busy_until: f64,
    pub clean_at: f64,
    pub play_active: bool,
    pub play_start: f64,
    pub play_end: f64,
    pub play_hits: u32,
    pub play_win: bool,
    pub sfx: u32,
}

pub fn rt_new(p: PetState) -> Runtime {
    Runtime {
        pet: p,
        fx: PetFx::default(),
        t: 0.0,
        sleeping: false,
        sleeping_prev: false,
        last_poke: -100.0,
        last_poke_bond: -100.0,
        poke_streak: 0,
        feed_busy_until: -100.0,
        clean_at: -100.0,
        play_active: false,
        play_start: -100.0,
        play_end: -100.0,
        play_hits: 0,
        play_win: false,
        sfx: 0,
    }
}

/// Returns the sound-effect bits raised since the last call and clears them.
pub fn rt_take_sfx(rt: &mut Runtime) -> u32 {
    let v = rt.sfx;
    rt.sfx = 0;
    v
}

fn rt_toast(rt: &mut Runtime, text: impl Into<String>, kind: u8, at: f64) {
    rt.fx.toast = text.into();
    rt.fx.toast_at = at;
    rt.fx.toast_kind = kind;
}

fn rt_reset_fx(rt: &mut Runtime) {
    rt.fx = PetFx {
        t: rt.t,
        ..PetFx::default()
    };
    rt.last_poke = -100.0;
    rt.last_poke_bond = -100.0;
    rt.poke_streak = 0;
    rt.feed_busy_until = -100.0;
    rt.clean_at = -100.0;
    rt.play_active = false;
    rt.play_start = -100.0;
    rt.play_end = -100.0;
    rt.play_hits = 0;
    rt.play_win = false;
}

/// Starts a new egg from the dried husk (or "reincarnate"): keeps the generation counter.
fn rt_new_egg(rt: &mut Runtime) {
    let ts = rt.pet.last_seen;
    rt.pet = pet_new_egg(ts, &rt.pet);
    rt_reset_fx(rt);
    rt_toast(rt, "NEW EGG!", 1, rt.t);
    rt.sfx |= SFX_NEW_EGG;
}

fn rt_finish_play(rt: &mut Runtime, won: bool) {
    rt.play_active = false;
    rt.play_win = won;
    rt.fx.play_win = won;
    rt.fx.play_end = rt.t - 0.001;
    rt.fx.play_hits = rt.play_hits;
}

/// One swing of the orb game: a hit only counts while the orb is in the glowing upper arc.
fn rt_swing(rt: &mut Runtime, _now: i64) -> bool {
    let (ox, oy) = play_orb_pos(rt.t, rt.play_start);
    if orb_in_strike(ox, oy) {
        rt.play_hits += 1;
        rt.fx.play_hits = rt.play_hits;
        rt.fx.hit_at = rt.t;
        rt.fx.hit_ok = true;
        rt.fx.orbit_at = rt.t;
        let _ = pet_play_reward(&mut rt.pet, 1, false);
        rt.sfx |= SFX_HIT;
        if rt.play_hits >= PLAY_HITS_TO_WIN {
            // Winning restores a joy heart and trims a little weight (no double bond).
            let _ = pet_play_reward(&mut rt.pet, 0, true);
            rt_finish_play(rt, true);
            rt_toast(rt, "WHEE!", 2, rt.t + 0.05);
            rt.sfx |= SFX_WIN;
        }
        return true;
    }
    // Missed swing: no penalty, just a little wobble from the jump.
    rt.fx.hit_at = rt.t;
    rt.fx.hit_ok = false;
    rt.sfx |= SFX_MISS;
    false
}

/// Applies a player action. Returns true when persistent state changed (save the pet).
pub fn rt_act(rt: &mut Runtime, act: u8, now: i64) -> bool {
    rt.fx.t = rt.t;
    let a = if act == ACT_SWING && !rt.play_active {
        ACT_POKE
    } else {
        act
    };
    // A dried-out pet restarts as a new egg on any interaction.
    if rt.pet.dead {
        rt_new_egg(rt);
        return true;
    }
    if a == ACT_NEW {
        return false;
    }
    // Egg: only poking does anything.
    if rt.pet.stage == STAGE_EGG {
        if a == ACT_POKE {
            rt.fx.poke_at = rt.t;
            rt.sfx |= SFX_POKE;
            let adv = pet_egg_poke(&mut rt.pet, now);
            if adv.hatched {
                rt.fx.hatch_at = rt.t;
                rt.fx.orbit_at = rt.t;
                rt.fx.progress = 0.0;
                rt_toast(
                    rt,
                    hatch_toast_text(rt.pet.blood),
                    hatch_toast_kind(rt.pet.blood),
                    rt.t,
                );
                rt.sfx |= SFX_HATCH;
                if blood_is_rare(rt.pet.blood) {
                    rt.sfx |= SFX_RARE;
                }
                return true;
            }
            return false;
        }
        rt.sfx |= SFX_REFUSE;
        rt_toast(rt, "IT'S AN EGG", 0, rt.t);
        return false;
    }
    // Asleep: pokes only produce a grumble.
    if rt.sleeping {
        if a == ACT_POKE || a == ACT_SWING {
            rt.fx.poke_at = rt.t;
            rt.sfx |= SFX_ANNOY;
            rt_toast(rt, "MRMPH...", 0, rt.t);
        } else {
            rt.sfx |= SFX_REFUSE;
            rt_toast(rt, "ZZZ...", 0, rt.t);
        }
        return false;
    }
    // Play session in progress: poking/playing becomes a swing.
    if rt.play_active {
        if a == ACT_POKE || a == ACT_PLAY || a == ACT_SWING {
            return rt_swing(rt, now);
        }
        if a == ACT_FEED || a == ACT_CLEAN {
            rt.sfx |= SFX_REFUSE;
            rt_toast(rt, "FINISH PLAY!", 0, rt.t);
            return false;
        }
        return false;
    }

    if a == ACT_FEED {
        if rt.t < rt.feed_busy_until {
            return false;
        }
        if pet_feed(&mut rt.pet, now) {
            rt.fx.feed_at = rt.t;
            rt.fx.feed_ok = true;
            rt.feed_busy_until = rt.t + FEED_TOTAL;
            rt.fx.orbit_at = rt.t + 0.7;
            rt_toast(rt, "YUM!", 1, rt.t + 0.52);
            rt.sfx |= SFX_FEED;
            return true;
        }
        // Refused: the morsel bounces off, the drop shakes its head.
        rt.fx.feed_at = rt.t;
        rt.fx.feed_ok = false;
        rt.feed_busy_until = rt.t + 1.2;
        rt_toast(rt, "TOO FULL", 3, rt.t + 0.12);
        rt.sfx |= SFX_REFUSE;
        return false;
    }
    if a == ACT_CLEAN {
        if rt.t < rt.clean_at + 0.35 {
            return false;
        }
        rt.clean_at = rt.t;
        let n = pet_clean(&mut rt.pet);
        rt.fx.clean_at = rt.t;
        rt.fx.clean_had = n as u8;
        if n > 0 {
            rt_toast(rt, "SPARKLE!", 2, rt.t + 0.1);
            rt.sfx |= SFX_WASH;
            return true;
        }
        rt_toast(rt, "ALL CLEAN", 0, rt.t + 0.05);
        return false;
    }
    if a == ACT_PLAY {
        rt.play_active = true;
        rt.play_start = rt.t;
        rt.play_end = rt.t + PLAY_ROUND_SECS;
        rt.play_hits = 0;
        rt.play_win = false;
        rt.fx.play_start = rt.play_start;
        rt.fx.play_end = rt.play_end;
        rt.fx.play_hits = 0;
        rt.fx.play_win = false;
        rt.fx.hit_at = -100.0;
        rt.fx.hit_ok = false;
        rt.fx.toast = String::new();
        rt.sfx |= SFX_PLAY;
        return false;
    }
    if a == ACT_POKE {
        // Poke-spam detection: three pokes inside ANNOY_WINDOW make the drop cross.
        if rt.t - rt.last_poke < ANNOY_WINDOW {
            rt.poke_streak += 1;
        } else {
            rt.poke_streak = 1;
        }
        rt.last_poke = rt.t;
        rt.fx.poke_at = rt.t;
        if rt.poke_streak >= 3 {
            rt.fx.annoyed_until = rt.t + ANNOY_DURATION;
            rt.poke_streak = 0;
            rt_toast(rt, "STOP IT!", 3, rt.t);
            rt.sfx |= SFX_ANNOY;
            return false;
        }
        rt.sfx |= SFX_POKE;
        if rt.t - rt.last_poke_bond >= POKE_BOND_COOLDOWN {
            rt.last_poke_bond = rt.t;
            let _ = pet_poke_reward(&mut rt.pet);
            rt.fx.orbit_at = rt.t;
            let n = rt.pet.pokes % 3;
            if n == 0 {
                rt_toast(rt, "SQUEAK", 0, rt.t);
            } else if n == 1 {
                rt_toast(rt, "HEE HEE", 1, rt.t);
            } else {
                rt_toast(rt, "HUGS!", 0, rt.t);
            }
            return true;
        }
        return false;
    }
    false
}

/// Advances the pet to wall time `now` (and animation clock `t`). Returns true when persistent
/// state changed (hatch, evolution, poop, death, a finished game, sleep boundary).
pub fn rt_tick(rt: &mut Runtime, now: i64, t: f64, sleeping: bool) -> bool {
    rt.t = t;
    rt.fx.t = t;
    let mut dirty = false;
    rt.sleeping = sleeping;

    let adv = pet_advance(
        &mut rt.pet,
        now,
        if sleeping { SLEEP_DRAIN_MULT } else { 1.0 },
    );
    if adv.hatched {
        rt.fx.hatch_at = t;
        rt.fx.orbit_at = t;
        rt.fx.poke_at = -100.0;
        rt_toast(
            rt,
            hatch_toast_text(rt.pet.blood),
            hatch_toast_kind(rt.pet.blood),
            t,
        );
        rt.sfx |= SFX_HATCH;
        if blood_is_rare(rt.pet.blood) {
            rt.sfx |= SFX_RARE;
        }
        dirty = true;
    }
    if adv.evolved {
        rt.fx.evolve_at = t;
        rt.fx.evolve_from = adv.evolved_from;
        rt.fx.evolve_to = rt.pet.stage;
        rt.fx.evolve_from_form = FORM_NONE;
        rt.fx.orbit_at = t;
        if rt.pet.stage == STAGE_ADULT {
            rt_toast(rt, format!("{}!", form_name(rt.pet.form)), 1, t);
        } else {
            rt_toast(rt, "GREW UP!", 1, t);
        }
        rt.sfx |= SFX_EVOLVE;
        if rt.play_active {
            rt_finish_play(rt, false);
        }
        dirty = true;
    }
    if adv.pooped {
        dirty = true;
    }
    if adv.died {
        rt_toast(rt, "DRIED OUT", 3, t);
        rt.fx.orbit_at = -100.0;
        rt.sfx |= SFX_DEATH;
        if rt.play_active {
            rt_finish_play(rt, false);
        }
        dirty = true;
    }

    // End-of-round handling (timeout or win already finished the round in rt_swing).
    if rt.play_active && (t >= rt.play_end || rt.sleeping || rt.pet.dead) {
        let timed_out = rt.play_end - t <= 0.0001;
        let had = rt.play_hits;
        rt.play_active = false;
        rt.play_win = false;
        rt.fx.play_win = false;
        rt.fx.play_hits = had;
        rt.fx.play_end = t - 0.001;
        if timed_out && !rt.sleeping && !rt.pet.dead {
            rt_toast(rt, "AWW...", 0, t);
            rt.sfx |= SFX_MISS;
        }
        dirty = true;
    }

    // Sleep/wake transitions.
    if rt.sleeping && !rt.sleeping_prev {
        rt.fx.orbit_at = -100.0;
        if rt.play_active {
            rt_finish_play(rt, false);
        }
        rt_toast(rt, "ZZZ...", 0, t);
        rt.sfx |= SFX_SLEEP;
    } else if !rt.sleeping && rt.sleeping_prev {
        rt_toast(rt, "GOOD MORNING", 0, t);
        rt.sfx |= SFX_WAKE;
    }
    rt.sleeping_prev = rt.sleeping;
    rt.fx.progress = stage_progress(&rt.pet, now);
    dirty
}

/// Starts a fresh egg at wall time `now` (generation +1), resetting transient effects.
pub fn rt_reset_egg(rt: &mut Runtime, now: i64) {
    rt.sfx = 0;
    rt.pet.last_seen = now;
    rt_new_egg(rt);
}

/// Updates the pointer-follow gaze (window mode); normalized to -1..1 relative to the pet.
pub fn rt_set_gaze(rt: &mut Runtime, gx: f64, gy: f64, live: bool) {
    rt.fx.gaze_x = gx.clamp(-1.0, 1.0);
    rt.fx.gaze_y = gy.clamp(-1.0, 1.0);
    rt.fx.gaze_live = live;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hatched_rt(now: i64, t: f64) -> Runtime {
        let mut rt = rt_new(pet_new(now, 1));
        rt.t = t;
        assert!(!rt_act(&mut rt, ACT_POKE, now));
        assert!(!rt_act(&mut rt, ACT_POKE, now));
        assert!(rt_act(&mut rt, ACT_POKE, now));
        assert_eq!(rt.pet.stage, STAGE_BABY);
        rt
    }

    #[test]
    fn feeding_through_runtime() {
        let now = 50_000;
        let mut rt = hatched_rt(now, 10.0);
        assert_eq!(rt.fx.hatch_at, 10.0);
        assert!(!rt_act(&mut rt, ACT_FEED, now));
        assert_eq!(rt.pet.feeds, 0);
        assert!(!rt.fx.feed_ok);
        assert_eq!(rt.fx.feed_at, 10.0);
        let _ = rt_tick(&mut rt, now + 1500, 11.4, false);
        assert!(rt.pet.hunger < 3.2);
        assert!(rt_act(&mut rt, ACT_FEED, now + 1500));
        assert_eq!(rt.pet.feeds, 1);
        assert!(rt.fx.feed_ok && rt.fx.feed_at == 11.4);
        assert_eq!(rt.pet.care_stage, 2);
        rt.t = 11.8;
        assert!(!rt_act(&mut rt, ACT_FEED, now + 1500));
        assert_eq!(rt.pet.feeds, 1);
        rt.t = 13.5;
        assert!(!rt_act(&mut rt, ACT_FEED, now + 1500));
        assert_eq!(rt.pet.feeds, 1);
        assert!(!rt.fx.feed_ok && rt.fx.toast == "TOO FULL");
    }

    #[test]
    fn poke_cooldown_toasts_and_spam_guard() {
        let now = 60_000;
        let mut rt = hatched_rt(now, 5.0);
        assert_eq!(rt.pet.pokes, 0);
        rt.t = 6.0;
        assert!(rt_act(&mut rt, ACT_POKE, now));
        assert_eq!(rt.pet.bond, 1);
        assert_eq!(rt.pet.pokes, 1);
        rt.t = 6.4;
        assert!(!rt_act(&mut rt, ACT_POKE, now));
        assert_eq!(rt.pet.bond, 1);
        rt.t = 8.0;
        assert!(rt_act(&mut rt, ACT_POKE, now));
        assert_eq!(rt.pet.bond, 2);
        rt.t = 8.2;
        assert!(!rt_act(&mut rt, ACT_POKE, now));
        rt.t = 8.4;
        assert!(!rt_act(&mut rt, ACT_POKE, now));
        assert!(rt.fx.annoyed_until > 8.4 && rt.fx.toast == "STOP IT!");
        rt.t = 12.0;
        let _ = rt_act(&mut rt, ACT_POKE, now);
        assert_eq!(rt.pet.bond, 3);
        assert_eq!(rt.fx.toast, "SQUEAK");
    }

    #[test]
    fn play_runtime_scores_only_in_strike_arc() {
        let now = 70_000;
        let mut rt = hatched_rt(now, 5.0);
        rt.pet.joy = 2.0;
        rt.pet.weight = 6;
        rt.t = 10.0;
        assert!(!rt_act(&mut rt, ACT_PLAY, now));
        assert!(rt.play_active && rt.play_start == 10.0);
        assert_eq!(rt.play_end, 10.0 + PLAY_ROUND_SECS);
        let _ = rt_tick(&mut rt, now, 10.0, false);
        assert!(!rt_act(&mut rt, ACT_POKE, now));
        assert_eq!(rt.play_hits, 0);
        let _ = rt_tick(&mut rt, now, 10.75, false);
        assert!(rt_act(&mut rt, ACT_SWING, now));
        assert_eq!(rt.play_hits, 1);
        assert_eq!(rt.pet.bond, 1);
        let _ = rt_tick(&mut rt, now, 13.75, false);
        assert!(rt_act(&mut rt, ACT_PLAY, now));
        assert_eq!(rt.play_hits, 2);
        assert_eq!(rt.pet.bond, 2);
        let _ = rt_tick(&mut rt, now, 16.75, false);
        assert!(rt_act(&mut rt, ACT_SWING, now));
        assert_eq!(rt.play_hits, 3);
        assert!(!rt.play_active && rt.fx.play_win);
        assert_eq!(rt.pet.joy, 3.0);
        assert_eq!(rt.pet.weight, 5);
        assert_eq!(rt.pet.plays, 1);
        assert_eq!(rt.pet.bond, 3);
        assert_eq!(rt.fx.toast, "WHEE!");
        rt.t = 30.0;
        let _ = rt_tick(&mut rt, now, 30.0, false);
        let _ = rt_act(&mut rt, ACT_PLAY, now);
        assert!(rt.play_active);
        let _ = rt_tick(&mut rt, now, 30.75, false);
        let _ = rt_act(&mut rt, ACT_SWING, now);
        assert_eq!(rt.play_hits, 1);
        let _ = rt_tick(&mut rt, now, 30.0 + PLAY_ROUND_SECS + 0.1, false);
        assert!(!rt.play_active && !rt.play_win && rt.fx.toast == "AWW...");
        assert_eq!(rt.pet.plays, 1);
    }

    #[test]
    fn wash_sleep_death_and_new_egg() {
        let now = 80_000;
        let mut rt = rt_new(pet_new(now, 2));
        rt.t = 2.0;
        let _ = rt_act(&mut rt, ACT_POKE, now);
        let _ = rt_act(&mut rt, ACT_POKE, now);
        let _ = rt_act(&mut rt, ACT_POKE, now);
        assert_eq!(rt.pet.stage, STAGE_BABY);
        assert!(!rt_act(&mut rt, ACT_CLEAN, now));
        assert!(rt.fx.toast == "ALL CLEAN" && rt.fx.clean_had == 0);
        rt.pet.poops = 2;
        rt.t = 5.0;
        assert!(rt_act(&mut rt, ACT_CLEAN, now));
        assert_eq!(rt.pet.poops, 0);
        assert!(rt.fx.clean_had == 2 && rt.fx.toast == "SPARKLE!");
        assert_eq!(rt.pet.bond, 2);
        rt.t = 7.0;
        let _ = rt_tick(&mut rt, now, 7.0, true);
        assert!(rt.sleeping && rt.sleeping_prev && rt.fx.toast == "ZZZ...");
        assert!(!rt_act(&mut rt, ACT_POKE, now));
        assert_eq!(rt.fx.toast, "MRMPH...");
        assert!(!rt_act(&mut rt, ACT_FEED, now));
        assert_eq!(rt.fx.toast, "ZZZ...");
        let _ = rt_tick(&mut rt, now, 8.0, false);
        assert!(!rt.sleeping && rt.fx.toast == "GOOD MORNING");
        rt.pet.hunger = 0.0;
        rt.pet.joy = 0.0;
        rt.pet.zero_since = now;
        let _ = rt_tick(&mut rt, now + STARVE_DEATH + 5, 9.0, false);
        assert!(rt.pet.dead && rt.fx.toast == "DRIED OUT");
        let _ = rt_act(&mut rt, ACT_POKE, now + STARVE_DEATH + 10);
        assert_eq!(rt.pet.stage, STAGE_EGG);
        assert!(!rt.pet.dead && rt.pet.gen == 3);
        assert!(rt.fx.toast == "NEW EGG!" && rt.fx.poke_at == -100.0);
        rt_set_gaze(&mut rt, 5.0, -0.5, true);
        assert!(rt.fx.gaze_x == 1.0 && rt.fx.gaze_y == -0.5 && rt.fx.gaze_live);
    }

    #[test]
    fn evolution_through_tick_and_sfx_bits() {
        let now = 90_000;
        let mut rt = hatched_rt(now, 1.0);
        rt.pet.care_stage = 8;
        assert!(rt_tick(&mut rt, now + 120, 5.0, false));
        assert_eq!(rt.pet.stage, STAGE_CHILD);
        assert!(rt.fx.evolve_at == 5.0);
        assert!(rt.fx.evolve_from == STAGE_BABY && rt.fx.evolve_to == STAGE_CHILD);
        assert_eq!(rt.fx.toast, "GREW UP!");
        assert_eq!(rt.fx.progress, 0.0);
        rt.pet.care_stage = 24;
        let t2 = now + 120 + 600;
        let _ = rt_tick(&mut rt, t2, 6.0, false);
        assert_eq!(rt.pet.stage, STAGE_TEEN);
        rt.pet.care_stage = 48;
        let t3 = t2 + 1800;
        let _ = rt_tick(&mut rt, t3, 7.0, false);
        assert_eq!(rt.pet.stage, STAGE_ADULT);
        assert_eq!(rt.pet.form, FORM_SANGUINE);
        assert_eq!(rt.fx.toast, "SANGUINE!");
        assert_eq!(rt.fx.evolve_to, STAGE_ADULT);
        assert!(rt.fx.progress > 0.99);
        assert_ne!(rt_take_sfx(&mut rt) & SFX_EVOLVE, 0);

        // Blood toast + rarity bits and per-action-family sfx.
        let mut p = pet_new(now, 1);
        p.blood = BLOOD_BOMBAY;
        let mut rare = rt_new(p);
        rare.t = 2.0;
        assert_eq!(rt_take_sfx(&mut rare), 0);
        let _ = rt_act(&mut rare, ACT_POKE, now);
        assert_eq!(rt_take_sfx(&mut rare), SFX_POKE);
        let _ = rt_act(&mut rare, ACT_POKE, now);
        let _ = rt_take_sfx(&mut rare);
        assert!(rt_act(&mut rare, ACT_POKE, now));
        let hb = rt_take_sfx(&mut rare);
        assert!((hb & SFX_POKE) != 0 && (hb & SFX_HATCH) != 0 && (hb & SFX_RARE) != 0);
        assert_eq!(rare.pet.blood, BLOOD_BOMBAY);
        assert!(rare.fx.toast == "RARE BOMBAY!" && rare.fx.toast_kind == 1);
        assert_eq!(rt_take_sfx(&mut rare), 0);
        assert!(!rt_act(&mut rare, ACT_FEED, now));
        assert_ne!(rt_take_sfx(&mut rare) & SFX_REFUSE, 0);
        let _ = rt_tick(&mut rare, now + 1500, 11.4, false);
        let _ = rt_take_sfx(&mut rare);
        assert!(rt_act(&mut rare, ACT_FEED, now + 1500));
        assert_ne!(rt_take_sfx(&mut rare) & SFX_FEED, 0);
        rare.pet.poops = 1;
        rare.t = 20.0;
        assert!(rt_act(&mut rare, ACT_CLEAN, now + 1500));
        assert_ne!(rt_take_sfx(&mut rare) & SFX_WASH, 0);
        rare.t = 30.0;
        let _ = rt_tick(&mut rare, now + 1500, 30.0, false);
        let _ = rt_take_sfx(&mut rare);
        let _ = rt_act(&mut rare, ACT_PLAY, now + 1500);
        assert_ne!(rt_take_sfx(&mut rare) & SFX_PLAY, 0);
        let _ = rt_act(&mut rare, ACT_SWING, now + 1500);
        assert_ne!(rt_take_sfx(&mut rare) & SFX_MISS, 0);
        let _ = rt_tick(&mut rare, now + 1500, 30.75, false);
        let _ = rt_act(&mut rare, ACT_SWING, now + 1500);
        assert_ne!(rt_take_sfx(&mut rare) & SFX_HIT, 0);
        let _ = rt_tick(&mut rare, now + 1500, 33.75, false);
        let _ = rt_act(&mut rare, ACT_SWING, now + 1500);
        let _ = rt_take_sfx(&mut rare);
        let _ = rt_tick(&mut rare, now + 1500, 36.75, false);
        let _ = rt_act(&mut rare, ACT_SWING, now + 1500);
        let wb = rt_take_sfx(&mut rare);
        assert!((wb & SFX_HIT) != 0 && (wb & SFX_WIN) != 0);
        rare.t = 40.0;
        rt_reset_egg(&mut rare, now + 2000);
        assert_ne!(rt_take_sfx(&mut rare) & SFX_NEW_EGG, 0);
        assert!(
            rare.pet.stage == STAGE_EGG && rare.pet.gen == 2 && rare.pet.blood == BLOOD_UNKNOWN
        );
        let mut q = pet_new(now, 1);
        q.blood = BLOOD_B_POS;
        let mut rq = rt_new(q);
        rq.t = 1.0;
        let _ = rt_act(&mut rq, ACT_POKE, now);
        let _ = rt_act(&mut rq, ACT_POKE, now);
        let _ = rt_act(&mut rq, ACT_POKE, now);
        assert!(rq.fx.toast == "B+ HATCHED!" && rq.fx.toast_kind == 0);
        assert_eq!(rt_take_sfx(&mut rq) & SFX_RARE, 0);
    }
}
