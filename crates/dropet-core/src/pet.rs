//! The pet's life: state, Tamagotchi-style care simulation, growth, care mistakes, adult
//! branches and the plain-text save format. No I/O and no clock calls: every function takes
//! the time it needs, so the simulation is deterministic and easy to test.

use crate::blood::*;
use crate::fx::clamp01;

pub const VERSION: &str = "0.1.0";
pub const SAVE_VERSION: u64 = 1;

pub const MAX_HEARTS: f64 = 4.0;

// ---- timing --------------------------------------------------------------------------------
/// Egg auto-hatches after this many seconds; three pokes hatch it sooner.
pub const HATCH_AGE: i64 = 90;
pub const HATCH_POKES: u64 = 3;

/// Stage-up gates: both real elapsed age AND care earned during the stage must be met.
pub const BABY_MIN_AGE: i64 = 120; // 2 min
pub const BABY_CARE: u64 = 8;
pub const CHILD_MIN_AGE: i64 = 600; // 10 min
pub const CHILD_CARE: u64 = 24;
pub const TEEN_MIN_AGE: i64 = 1800; // 30 min
pub const TEEN_CARE: u64 = 48;

/// Heart drains: full belly lasts ~2 hours, full joy ~2h40m; sleep drains at 1/4 speed.
pub const HUNGER_DRAIN_SECS: f64 = 1800.0; // 1 heart per 30 min awake
pub const JOY_DRAIN_SECS: f64 = 2400.0; // 1 heart per 40 min awake
pub const SLEEP_DRAIN_MULT: f64 = 0.25;
/// Average awake fraction over a 24h day (16h awake, 8h asleep at 1/4 speed).
pub const SLEEP_AVG_FACTOR: f64 = 0.71875;

/// A care mistake: a heart meter left empty longer than this.
pub const MISTAKE_GRACE: i64 = 480; // 8 min
/// With both meters empty this long the drop dries out ("dies").
pub const STARVE_DEATH: i64 = 43200; // 12 h

// transient logic cooldowns (seconds, on the animation clock)
pub const POKE_BOND_COOLDOWN: f64 = 1.0;
pub const FEED_COOLDOWN: f64 = 1.6;
pub const PLAY_ROUND_SECS: f64 = 15.0;
pub const PLAY_ORBIT_SECS: f64 = 3.0;
pub const PLAY_HITS_TO_WIN: u32 = 3;
pub const ANNOY_WINDOW: f64 = 0.5;
pub const ANNOY_DURATION: f64 = 2.2;

pub fn stage_name(stage: u8) -> &'static str {
    match stage {
        STAGE_EGG => "EGG",
        STAGE_BABY => "BABY",
        STAGE_CHILD => "CHILD",
        STAGE_TEEN => "TEEN",
        _ => "ADULT",
    }
}

pub fn form_name(form: u8) -> &'static str {
    match form {
        FORM_SANGUINE => "SANGUINE",
        FORM_CLOT => "CLOT",
        FORM_CURDLE => "CURDLE",
        _ => "",
    }
}

/// The word shown in the top-right HUD.
pub fn pet_label(p: &PetState) -> &'static str {
    if p.dead {
        return "DRIED";
    }
    if p.stage == STAGE_ADULT && p.form != FORM_NONE {
        return form_name(p.form);
    }
    stage_name(p.stage)
}

pub fn care_needed(stage: u8) -> u64 {
    match stage {
        STAGE_BABY => BABY_CARE,
        STAGE_CHILD => CHILD_CARE,
        STAGE_TEEN => TEEN_CARE,
        _ => 0,
    }
}

pub fn age_needed(stage: u8) -> i64 {
    match stage {
        STAGE_BABY => BABY_MIN_AGE,
        STAGE_CHILD => CHILD_MIN_AGE,
        STAGE_TEEN => TEEN_MIN_AGE,
        _ => 0,
    }
}

/// Hearts as drawn in the HUD: nearest whole heart.
pub fn hearts_shown(v: f64) -> u64 {
    let x = v.clamp(0.0, MAX_HEARTS);
    let n = (x + 0.5).floor() as u64;
    if n > 4 {
        4
    } else {
        n
    }
}

/// Adult branch from lifetime care mistakes: 0-1 -> Sanguine, 2-4 -> Clot, 5+ -> Curdle.
pub fn adult_form_for(mistakes: u64) -> u8 {
    if mistakes <= 1 {
        FORM_SANGUINE
    } else if mistakes <= 4 {
        FORM_CLOT
    } else {
        FORM_CURDLE
    }
}

pub fn local_hour_of(local_secs: i64) -> i64 {
    let s = local_secs % 86400;
    let s2 = if s < 0 { s + 86400 } else { s };
    s2 / 3600
}

/// Night schedule: the drop sleeps 23:00-06:59 local time.
pub fn sleep_hour(hour: i64) -> bool {
    !(7..23).contains(&hour)
}

#[derive(Clone, Debug)]
pub struct PetState {
    pub version: u64,
    pub gen: u64,
    pub stage: u8,
    pub form: u8,
    pub blood: u8,
    pub dead: bool,
    pub born_at: i64,
    pub stage_at: i64,
    pub hatched_at: i64,
    pub dead_at: i64,
    pub last_seen: i64,
    pub hunger: f64,
    pub joy: f64,
    pub bond: u64,
    pub care_stage: u64,
    pub mistakes: u64,
    pub zero_since: i64,
    pub hunger_zero_since: i64,
    pub joy_zero_since: i64,
    pub hunger_mistake: bool,
    pub joy_mistake: bool,
    pub weight: u64,
    pub poops: u8,
    pub poops_due: u8,
    pub poop_due_at: i64,
    pub egg_pokes: u64,
    pub feeds: u64,
    pub plays: u64,
    pub pokes: u64,
    pub cleans: u64,
}

impl Default for PetState {
    fn default() -> Self {
        Self {
            version: SAVE_VERSION,
            gen: 1,
            stage: STAGE_EGG,
            form: FORM_NONE,
            blood: BLOOD_UNKNOWN,
            dead: false,
            born_at: 0,
            stage_at: 0,
            hatched_at: 0,
            dead_at: 0,
            last_seen: 0,
            hunger: MAX_HEARTS,
            joy: MAX_HEARTS,
            bond: 0,
            care_stage: 0,
            mistakes: 0,
            zero_since: 0,
            hunger_zero_since: 0,
            joy_zero_since: 0,
            hunger_mistake: false,
            joy_mistake: false,
            weight: 5,
            poops: 0,
            poops_due: 0,
            poop_due_at: 0,
            egg_pokes: 0,
            feeds: 0,
            plays: 0,
            pokes: 0,
            cleans: 0,
        }
    }
}

/// A fresh egg. `gen` is the lineage number (1 for the first pet).
pub fn pet_new(now: i64, gen: u64) -> PetState {
    PetState {
        version: SAVE_VERSION,
        gen: if gen < 1 { 1 } else { gen },
        born_at: now,
        stage_at: now,
        last_seen: now,
        ..PetState::default()
    }
}

/// A new egg after a dried-out pet, keeping the generation counter.
pub fn pet_new_egg(now: i64, old: &PetState) -> PetState {
    pet_new(now, old.gen + 1)
}

/// What an advance did (so the runtime can kick off hatch/evolve/death/poop animations).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Advance {
    pub hatched: bool,
    pub evolved: bool,
    pub evolved_from: u8,
    pub new_form: u8,
    pub died: bool,
    pub pooped: bool,
}

pub fn pet_hatch(pet: &mut PetState, now: i64) {
    // Roll the blood type once, when the shell opens (a forced type set on the egg is kept).
    if pet.blood == BLOOD_UNKNOWN || pet.blood >= BLOOD_COUNT {
        let seed = hash3(
            (now as u64) ^ (pet.born_at as u64),
            pet.gen,
            pet.egg_pokes.wrapping_add(0x51ed270b),
        );
        pet.blood = blood_roll(seed);
    }
    pet.stage = STAGE_BABY;
    pet.hatched_at = now;
    pet.stage_at = now;
    pet.care_stage = 0;
    pet.egg_pokes = 0;
    pet.hunger = MAX_HEARTS;
    pet.joy = MAX_HEARTS;
    pet.poops_due = 0;
    pet.poop_due_at = 0;
}

/// Pokes the egg. Returns an `Advance` with `hatched = true` when the shell cracks open.
pub fn pet_egg_poke(pet: &mut PetState, now: i64) -> Advance {
    let mut adv = Advance::default();
    if pet.dead || pet.stage != STAGE_EGG {
        return adv;
    }
    pet.egg_pokes += 1;
    if pet.egg_pokes >= HATCH_POKES {
        pet_hatch(pet, now);
        adv.hatched = true;
    }
    adv
}

/// Advances the simulation to `now`. `sleep_factor` is the drain multiplier over the elapsed
/// interval: live ticks pass 1.0 (awake) or 0.25 (asleep); offline catch-up passes
/// `SLEEP_AVG_FACTOR`. Handles auto-hatching, heart drain, care mistakes, digestion/poop,
/// drying out and stage evolution, returning what changed.
pub fn pet_advance(pet: &mut PetState, now: i64, sleep_factor: f64) -> Advance {
    let mut adv = Advance::default();
    if pet.last_seen <= 0 {
        pet.last_seen = now;
        if pet.stage_at <= 0 {
            pet.stage_at = now;
        }
        if pet.born_at <= 0 {
            pet.born_at = now;
        }
        return adv;
    }
    if now <= pet.last_seen {
        return adv;
    }
    let from = pet.last_seen;
    let dt = now - from;
    if pet.dead {
        pet.last_seen = now;
        return adv;
    }
    if pet.stage == STAGE_EGG {
        if now - pet.stage_at >= HATCH_AGE {
            pet_hatch(pet, now);
            adv.hatched = true;
        }
        pet.last_seen = now;
        return adv;
    }

    let fac = sleep_factor.clamp(0.0, 1.0);
    let rh = fac / HUNGER_DRAIN_SECS;
    let rj = fac / JOY_DRAIN_SECS;
    let h0 = pet.hunger;
    let j0 = pet.joy;
    let dt_f = dt as f64;

    // Analytic time each meter reached zero inside this interval.
    let h_hit = if h0 <= 0.015 {
        if pet.hunger_zero_since > 0 {
            pet.hunger_zero_since
        } else {
            from
        }
    } else if rh > 0.0 {
        let tt = from + (h0 / rh) as i64;
        if tt <= now {
            tt
        } else {
            0
        }
    } else {
        0
    };
    let j_hit = if j0 <= 0.015 {
        if pet.joy_zero_since > 0 {
            pet.joy_zero_since
        } else {
            from
        }
    } else if rj > 0.0 {
        let tt = from + (j0 / rj) as i64;
        if tt <= now {
            tt
        } else {
            0
        }
    } else {
        0
    };

    let nh = h0 - rh * dt_f;
    pet.hunger = nh.clamp(0.0, MAX_HEARTS);
    let nj = j0 - rj * dt_f;
    pet.joy = nj.clamp(0.0, MAX_HEARTS);

    if pet.hunger <= 0.015 {
        pet.hunger = 0.0;
        if pet.hunger_zero_since == 0 {
            pet.hunger_zero_since = if h_hit > 0 { h_hit } else { from };
        }
        if !pet.hunger_mistake && now - pet.hunger_zero_since >= MISTAKE_GRACE {
            pet.mistakes += 1;
            pet.hunger_mistake = true;
        }
    } else {
        pet.hunger_zero_since = 0;
        pet.hunger_mistake = false;
    }
    if pet.joy <= 0.015 {
        pet.joy = 0.0;
        if pet.joy_zero_since == 0 {
            pet.joy_zero_since = if j_hit > 0 { j_hit } else { from };
        }
        if !pet.joy_mistake && now - pet.joy_zero_since >= MISTAKE_GRACE {
            pet.mistakes += 1;
            pet.joy_mistake = true;
        }
    } else {
        pet.joy_zero_since = 0;
        pet.joy_mistake = false;
    }

    if pet.hunger <= 0.015 && pet.joy <= 0.015 {
        if pet.zero_since == 0 {
            let zs = if pet.hunger_zero_since > pet.joy_zero_since {
                pet.hunger_zero_since
            } else {
                pet.joy_zero_since
            };
            pet.zero_since = if zs > 0 { zs } else { now };
        }
        if now - pet.zero_since >= STARVE_DEATH {
            pet.dead = true;
            pet.dead_at = pet.zero_since + STARVE_DEATH;
            adv.died = true;
            pet.last_seen = now;
            return adv;
        }
    } else {
        pet.zero_since = 0;
    }

    // Digestion: each pending poop lands (max 3 on the ledge).
    let mut guard = 0u32;
    while pet.poops_due > 0
        && pet.poop_due_at > 0
        && now >= pet.poop_due_at
        && pet.poops < 3
        && guard < 4
    {
        pet.poops += 1;
        pet.poops_due -= 1;
        adv.pooped = true;
        if pet.poops_due > 0 && pet.poops < 3 {
            pet.poop_due_at += 45;
        } else {
            pet.poop_due_at = 0;
            pet.poops_due = 0;
        }
        guard += 1;
    }

    // Evolution: age AND care earned in this stage.
    if pet.stage >= STAGE_BABY && pet.stage < STAGE_ADULT {
        let na = age_needed(pet.stage);
        let nc = care_needed(pet.stage);
        let age_ok = now - pet.stage_at >= na;
        let care_ok = pet.care_stage >= nc;
        if age_ok && care_ok {
            let prev = pet.stage;
            pet.stage = if pet.stage >= STAGE_ADULT {
                STAGE_ADULT
            } else {
                pet.stage + 1
            };
            pet.care_stage = 0;
            pet.stage_at = now;
            adv.evolved = true;
            adv.evolved_from = prev;
            if pet.stage == STAGE_ADULT {
                pet.form = adult_form_for(pet.mistakes);
                adv.new_form = pet.form;
            }
        }
    }
    pet.last_seen = now;
    adv
}

/// Feeds a meal. Refused when dead, still an egg, or the belly already reads 4 hearts.
pub fn pet_feed(pet: &mut PetState, now: i64) -> bool {
    if pet.dead || pet.stage == STAGE_EGG {
        return false;
    }
    if hearts_shown(pet.hunger) >= 4 {
        return false;
    }
    pet.hunger += 1.0;
    if pet.hunger > MAX_HEARTS {
        pet.hunger = MAX_HEARTS;
    }
    pet.hunger_zero_since = 0;
    pet.hunger_mistake = false;
    pet.bond += 2;
    pet.care_stage += 2;
    pet.weight += 1;
    pet.feeds += 1;
    if pet.poops_due < 3 {
        pet.poops_due += 1;
    }
    if pet.poop_due_at == 0 {
        pet.poop_due_at = now + 38 + (hash2(pet.feeds, now as u64) % 28) as i64;
    }
    true
}

/// Care reward for one play session: +1 bond per orb hit (capped at 3) and, on a win, one joy
/// heart and a little weight loss.
pub fn pet_play_reward(pet: &mut PetState, hits: u32, won: bool) -> u64 {
    if pet.dead || pet.stage == STAGE_EGG {
        return 0;
    }
    if hits == 0 && !won {
        return 0;
    }
    let h = if hits > PLAY_HITS_TO_WIN {
        PLAY_HITS_TO_WIN as u64
    } else {
        hits as u64
    };
    pet.bond += h;
    pet.care_stage += h;
    if won {
        pet.joy += 1.0;
        if pet.joy > MAX_HEARTS {
            pet.joy = MAX_HEARTS;
        }
        pet.joy_zero_since = 0;
        pet.joy_mistake = false;
        if pet.weight > 3 {
            pet.weight -= 1;
        }
        pet.plays += 1;
    }
    h
}

/// Care reward for a poke (the caller enforces the cooldown / anti-spam rules).
pub fn pet_poke_reward(pet: &mut PetState) -> bool {
    if pet.dead || pet.stage == STAGE_EGG {
        return false;
    }
    pet.bond += 1;
    pet.care_stage += 1;
    pet.pokes += 1;
    true
}

/// Cleans the ledge. Returns how many poops were removed.
pub fn pet_clean(pet: &mut PetState) -> u64 {
    let n = pet.poops as u64;
    pet.poops = 0;
    if n > 0 {
        pet.bond += n;
        pet.care_stage += n;
        pet.cleans += 1;
    }
    n
}

/// Progress toward the next stage, 0..1.
pub fn stage_progress(pet: &PetState, now: i64) -> f64 {
    if pet.dead {
        return 0.0;
    }
    if pet.stage == STAGE_EGG {
        let a = (now - pet.stage_at) as f64 / HATCH_AGE as f64;
        let b = pet.egg_pokes as f64 / HATCH_POKES as f64;
        let m = if a > b { a } else { b };
        return clamp01(m);
    }
    if pet.stage >= STAGE_ADULT {
        return 1.0;
    }
    let na = age_needed(pet.stage);
    let nc = care_needed(pet.stage);
    let fa = if na > 0 {
        (now - pet.stage_at) as f64 / na as f64
    } else {
        1.0
    };
    let fc = if nc > 0 {
        pet.care_stage as f64 / nc as f64
    } else {
        1.0
    };
    let m = if fa < fc { fa } else { fc };
    clamp01(m)
}

// ---------------------------------------------------------------------------
// plain-text save format (stable, human-readable, forgiving on parse)
// ---------------------------------------------------------------------------

fn put_i64(s: &mut String, key: &str, n: i64) {
    s.push_str(key);
    s.push('=');
    s.push_str(&n.to_string());
    s.push('\n');
}

pub fn pet_serialize(p: &PetState) -> String {
    let mut s = String::from("dropet=1\n");
    put_i64(&mut s, "v", SAVE_VERSION as i64);
    put_i64(&mut s, "gen", p.gen as i64);
    put_i64(&mut s, "stage", p.stage as i64);
    put_i64(&mut s, "form", p.form as i64);
    put_i64(&mut s, "blood", p.blood as i64);
    put_i64(&mut s, "dead", if p.dead { 1 } else { 0 });
    put_i64(&mut s, "born", p.born_at);
    put_i64(&mut s, "stage_at", p.stage_at);
    put_i64(&mut s, "hatched", p.hatched_at);
    put_i64(&mut s, "dead_at", p.dead_at);
    put_i64(&mut s, "last_seen", p.last_seen);
    put_i64(&mut s, "hunger_m", (p.hunger * 1000.0).round() as i64);
    put_i64(&mut s, "joy_m", (p.joy * 1000.0).round() as i64);
    put_i64(&mut s, "bond", p.bond as i64);
    put_i64(&mut s, "care_stage", p.care_stage as i64);
    put_i64(&mut s, "mistakes", p.mistakes as i64);
    put_i64(&mut s, "zero_since", p.zero_since);
    put_i64(&mut s, "h_zero_since", p.hunger_zero_since);
    put_i64(&mut s, "j_zero_since", p.joy_zero_since);
    put_i64(&mut s, "h_mistake", if p.hunger_mistake { 1 } else { 0 });
    put_i64(&mut s, "j_mistake", if p.joy_mistake { 1 } else { 0 });
    put_i64(&mut s, "weight", p.weight as i64);
    put_i64(&mut s, "poops", p.poops as i64);
    put_i64(&mut s, "poops_due", p.poops_due as i64);
    put_i64(&mut s, "poop_due_at", p.poop_due_at);
    put_i64(&mut s, "egg_pokes", p.egg_pokes as i64);
    put_i64(&mut s, "feeds", p.feeds as i64);
    put_i64(&mut s, "plays", p.plays as i64);
    put_i64(&mut s, "pokes", p.pokes as i64);
    put_i64(&mut s, "cleans", p.cleans as i64);
    s
}

fn clamp_u8(v: i64, lo: i64, hi: i64) -> u8 {
    let x = if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    };
    x as u8
}

fn clamp_heart(v: i64) -> f64 {
    (v as f64 / 1000.0).clamp(0.0, MAX_HEARTS)
}

fn nonneg(v: i64) -> i64 {
    if v < 0 {
        0
    } else {
        v
    }
}

/// Parses the save text. Returns `None` when it isn't a dropet save at all.
pub fn pet_parse(text: &str) -> Option<PetState> {
    let mut out = PetState::default();
    let mut saw = false;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(eq) = line.find('=') {
            let k = line[..eq].trim();
            let v = line[eq + 1..].trim();
            let iv = v.parse::<i64>().unwrap_or(0);
            match k {
                "dropet" => saw = true,
                "v" => out.version = nonneg(iv) as u64,
                "gen" => out.gen = nonneg(iv) as u64,
                "stage" => out.stage = clamp_u8(iv, 0, 4),
                "form" => out.form = clamp_u8(iv, 0, 3),
                "blood" => {
                    out.blood = if iv >= 0 && iv < BLOOD_COUNT as i64 {
                        iv as u8
                    } else {
                        BLOOD_UNKNOWN
                    }
                }
                "dead" => out.dead = iv != 0,
                "born" => out.born_at = nonneg(iv),
                "stage_at" => out.stage_at = nonneg(iv),
                "hatched" => out.hatched_at = nonneg(iv),
                "dead_at" => out.dead_at = nonneg(iv),
                "last_seen" => out.last_seen = nonneg(iv),
                "hunger_m" => out.hunger = clamp_heart(iv),
                "joy_m" => out.joy = clamp_heart(iv),
                "bond" => out.bond = nonneg(iv) as u64,
                "care_stage" => out.care_stage = nonneg(iv) as u64,
                "mistakes" => out.mistakes = nonneg(iv) as u64,
                "zero_since" => out.zero_since = nonneg(iv),
                "h_zero_since" => out.hunger_zero_since = nonneg(iv),
                "j_zero_since" => out.joy_zero_since = nonneg(iv),
                "h_mistake" => out.hunger_mistake = iv != 0,
                "j_mistake" => out.joy_mistake = iv != 0,
                "weight" => out.weight = nonneg(iv) as u64,
                "poops" => out.poops = clamp_u8(iv, 0, 3),
                "poops_due" => out.poops_due = clamp_u8(iv, 0, 3),
                "poop_due_at" => out.poop_due_at = nonneg(iv),
                "egg_pokes" => out.egg_pokes = nonneg(iv) as u64,
                "feeds" => out.feeds = nonneg(iv) as u64,
                "plays" => out.plays = nonneg(iv) as u64,
                "pokes" => out.pokes = nonneg(iv) as u64,
                "cleans" => out.cleans = nonneg(iv) as u64,
                _ => {}
            }
        }
    }
    if !saw {
        return None;
    }
    if out.gen < 1 {
        out.gen = 1;
    }
    if out.weight < 1 {
        out.weight = 1;
    }
    if out.stage == STAGE_EGG {
        out.hunger = MAX_HEARTS;
        out.joy = MAX_HEARTS;
        out.form = FORM_NONE;
        out.dead = false;
    }
    if out.stage == STAGE_ADULT && out.form == FORM_NONE {
        out.form = adult_form_for(out.mistakes);
    }
    if out.stage != STAGE_ADULT {
        out.form = FORM_NONE;
    }
    Some(out)
}

/// Unused today but kept as a small helper for hosts formatting durations.
pub fn fmt_age(secs: i64) -> String {
    let s = if secs < 0 { 0 } else { secs };
    let d = s / 86400;
    let h = (s % 86400) / 3600;
    let m = (s % 3600) / 60;
    let ss = s % 60;
    if d > 0 {
        format!("{d}d {h}h {m}m")
    } else if h > 0 {
        format!("{h}h {m}m {ss}s")
    } else {
        format!("{m}m {ss}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hatch(p: &mut PetState, now: i64) {
        let _ = pet_egg_poke(p, now);
        let _ = pet_egg_poke(p, now);
        let _ = pet_egg_poke(p, now);
        assert_eq!(p.stage, STAGE_BABY);
    }

    #[test]
    fn hearts_labels_and_branches() {
        assert_eq!(hearts_shown(4.0), 4);
        assert_eq!(hearts_shown(3.6), 4);
        assert_eq!(hearts_shown(3.4), 3);
        assert_eq!(hearts_shown(0.4), 0);
        assert_eq!(hearts_shown(0.5), 1);
        assert_eq!(hearts_shown(-2.0), 0);
        assert_eq!(stage_name(STAGE_EGG), "EGG");
        assert_eq!(stage_name(STAGE_TEEN), "TEEN");
        assert_eq!(adult_form_for(0), FORM_SANGUINE);
        assert_eq!(adult_form_for(1), FORM_SANGUINE);
        assert_eq!(adult_form_for(2), FORM_CLOT);
        assert_eq!(adult_form_for(4), FORM_CLOT);
        assert_eq!(adult_form_for(5), FORM_CURDLE);
        assert_eq!(form_name(FORM_CURDLE), "CURDLE");
        let p = pet_new(1000, 1);
        assert_eq!(pet_label(&p), "EGG");
        assert_eq!(care_needed(STAGE_BABY), 8);
        assert_eq!(age_needed(STAGE_TEEN), 1800);
        assert_eq!(local_hour_of(1000), 0);
        assert_eq!(local_hour_of(86400 + 23 * 3600), 23);
        assert_eq!(local_hour_of(-1800), 23);
        assert!(sleep_hour(23) && sleep_hour(3) && !sleep_hour(7) && !sleep_hour(22));
    }

    #[test]
    fn egg_hatches_after_three_pokes_or_ninety_seconds() {
        let now = 10_000;
        let mut a = pet_new(now, 1);
        let adv1 = pet_egg_poke(&mut a, now + 5);
        assert!(!adv1.hatched && a.egg_pokes == 1);
        let _ = pet_egg_poke(&mut a, now + 6);
        let adv3 = pet_egg_poke(&mut a, now + 7);
        assert!(adv3.hatched && a.stage == STAGE_BABY);
        assert_eq!(a.hatched_at, now + 7);
        assert_eq!(a.stage_at, now + 7);
        assert_eq!(a.egg_pokes, 0);
        assert_eq!(a.hunger, 4.0);
        assert_eq!(a.joy, 4.0);
        let mut b = pet_new(now, 1);
        let adv_t = pet_advance(&mut b, now + HATCH_AGE - 1, 1.0);
        assert!(!adv_t.hatched && b.stage == STAGE_EGG);
        let adv_h = pet_advance(&mut b, now + HATCH_AGE, 1.0);
        assert!(adv_h.hatched && b.stage == STAGE_BABY);
        let adv_n = pet_egg_poke(&mut b, now + HATCH_AGE + 1);
        assert!(!adv_n.hatched && b.egg_pokes == 0);
    }

    #[test]
    fn feeding_fullness_care_and_digestion() {
        let now = 50_000;
        let mut p = pet_new(now, 1);
        assert!(!pet_feed(&mut p, now));
        hatch(&mut p, now);
        assert_eq!(p.hunger, 4.0);
        assert!(!pet_feed(&mut p, now));
        assert_eq!(p.bond, 0);
        assert!(pet_poke_reward(&mut p));
        assert_eq!(p.bond, 1);
        let t = now + 1400;
        let a1 = pet_advance(&mut p, t, 1.0);
        assert!(!a1.evolved);
        assert!(p.hunger > 3.2 && p.hunger < 3.3);
        assert_eq!(hearts_shown(p.hunger), 3);
        assert!(pet_feed(&mut p, t));
        assert_eq!(p.hunger, 4.0);
        assert_eq!(p.bond, 3);
        assert_eq!(p.care_stage, 3);
        assert_eq!(p.weight, 6);
        assert_eq!(p.feeds, 1);
        assert_eq!(p.poops_due, 1);
        let due = p.poop_due_at;
        let a2 = pet_advance(&mut p, due - 1, 1.0);
        assert!(!a2.pooped && p.poops == 0);
        let a3 = pet_advance(&mut p, due, 1.0);
        assert!(a3.pooped && p.poops == 1 && p.poops_due == 0 && p.poop_due_at == 0);
        let before = p.care_stage;
        assert_eq!(pet_clean(&mut p), 1);
        assert!(p.poops == 0 && p.care_stage == before + 1 && p.cleans == 1);
        assert_eq!(pet_clean(&mut p), 0);
    }

    #[test]
    fn growth_needs_age_and_care_and_branches_follow_mistakes() {
        let now = 100_000;
        let mut p = pet_new(now, 1);
        hatch(&mut p, now);
        for _ in 0..8 {
            assert!(pet_poke_reward(&mut p));
        }
        let e0 = pet_advance(&mut p, now + 119, 1.0);
        assert!(!e0.evolved && p.stage == STAGE_BABY && p.care_stage == 8);
        let e1 = pet_advance(&mut p, now + 120, 1.0);
        assert!(e1.evolved && e1.evolved_from == STAGE_BABY && p.stage == STAGE_CHILD);
        assert_eq!(p.care_stage, 0);
        assert_eq!(p.stage_at, now + 120);
        assert_eq!(stage_progress(&p, p.stage_at), 0.0);
        let _ = pet_play_reward(&mut p, 3, true);
        assert_eq!(p.care_stage, 3);
        let sa = p.stage_at;
        let _ = pet_advance(&mut p, sa + 599, 1.0);
        assert_eq!(p.stage, STAGE_CHILD);
        let _ = pet_advance(&mut p, sa + 600, 1.0);
        assert_eq!(p.stage, STAGE_CHILD);
        assert_eq!(p.care_stage, 3);

        // Adult branches by lifetime mistake count.
        for (mistakes, want) in [(1u64, FORM_SANGUINE), (3, FORM_CLOT), (6, FORM_CURDLE)] {
            let mut q = pet_new(now, 1);
            hatch(&mut q, now);
            q.mistakes = mistakes;
            q.care_stage = 8;
            assert!(pet_advance(&mut q, now + 120, 1.0).evolved);
            assert_eq!(q.stage, STAGE_CHILD);
            q.care_stage = 24;
            let sa = q.stage_at;
            assert!(pet_advance(&mut q, sa + 600, 1.0).evolved);
            assert_eq!(q.stage, STAGE_TEEN);
            q.care_stage = 48;
            let sa = q.stage_at;
            let e3 = pet_advance(&mut q, sa + 1800, 1.0);
            assert!(e3.evolved && q.stage == STAGE_ADULT);
            assert_eq!(e3.new_form, want);
            assert_eq!(q.form, want);
            assert_eq!(pet_label(&q), form_name(want));
            q.care_stage = 999;
            let sa = q.stage_at;
            let e4 = pet_advance(&mut q, sa + 99999, 1.0);
            assert!(!e4.evolved && q.stage == STAGE_ADULT);
        }
    }

    #[test]
    fn drain_sleep_mistakes_and_death() {
        let now = 2_000_000;
        let mut p = pet_new(now, 1);
        hatch(&mut p, now);
        let a = pet_advance(&mut p, now + 7200, 1.0);
        assert_eq!(p.hunger, 0.0);
        assert!(!a.died);
        assert!(p.joy > 0.9 && p.joy < 1.1);
        assert_eq!(p.mistakes, 0);
        assert!(p.hunger_zero_since > now);
        let _ = pet_advance(&mut p, now + 7200 + MISTAKE_GRACE, 1.0);
        assert_eq!(p.mistakes, 1);
        assert!(p.hunger_mistake);
        let _ = pet_advance(&mut p, now + 7200 + MISTAKE_GRACE + 60, 1.0);
        assert_eq!(p.mistakes, 1);
        assert!(pet_feed(&mut p, now + 7600));
        assert!(!p.hunger_mistake);
        assert_eq!(p.hunger_zero_since, 0);
        // Sleep drains 1/4 speed.
        let mut q = pet_new(now, 1);
        hatch(&mut q, now);
        let _ = pet_advance(&mut q, now + 7200, SLEEP_DRAIN_MULT);
        assert!(q.hunger > 2.99 && q.hunger < 3.01);
        assert!(q.joy > 3.2 && q.joy < 3.3);

        let mut d = pet_new(now, 1);
        hatch(&mut d, now);
        d.joy = 0.0;
        let a1 = pet_advance(&mut d, now + 7200, 1.0);
        assert!(!a1.died && d.zero_since > now);
        assert_eq!(d.mistakes, 1);
        assert!(d.joy_mistake && !d.hunger_mistake);
        let a2 = pet_advance(&mut d, now + 7200 + MISTAKE_GRACE + 5, 1.0);
        assert!(!a2.died && d.mistakes == 2);
        let t_zero = d.zero_since;
        let a3 = pet_advance(&mut d, t_zero + STARVE_DEATH - 1, 1.0);
        assert!(!a3.died && !d.dead);
        let a4 = pet_advance(&mut d, t_zero + STARVE_DEATH, 1.0);
        assert!(a4.died && d.dead);
        assert_eq!(pet_label(&d), "DRIED");
        assert!(!pet_feed(&mut d, t_zero + STARVE_DEATH + 10));
        assert!(!pet_poke_reward(&mut d));
        let q2 = pet_new_egg(t_zero + STARVE_DEATH + 600, &d);
        assert!(q2.gen == 2 && q2.stage == STAGE_EGG && !q2.dead && q2.bond == 0);
    }

    #[test]
    fn offline_catchup_analytic_zero_crossings() {
        let now = 4_000_000;
        let mut p = pet_new(now, 1);
        hatch(&mut p, now);
        let a = pet_advance(&mut p, now + 5 * 3600, SLEEP_AVG_FACTOR);
        assert_eq!(p.hunger, 0.0);
        assert_eq!(p.joy, 0.0);
        assert_eq!(p.mistakes, 2);
        assert!(!a.died && p.zero_since > now);
        let zero = p.zero_since;
        let a2 = pet_advance(&mut p, zero + STARVE_DEATH - 10, SLEEP_AVG_FACTOR);
        assert!(!a2.died && !p.dead);
        let a3 = pet_advance(&mut p, zero + STARVE_DEATH, SLEEP_AVG_FACTOR);
        assert!(a3.died && p.dead);
    }

    #[test]
    fn save_roundtrip_and_forgiveness() {
        let now = 5_000_000;
        let mut p = pet_new(now, 3);
        hatch(&mut p, now);
        p.blood = BLOOD_BOMBAY;
        p.hunger = 2.345;
        p.joy = 1.5;
        p.bond = 12;
        p.care_stage = 5;
        p.mistakes = 2;
        p.weight = 7;
        p.poops = 2;
        p.poops_due = 1;
        p.poop_due_at = now + 40;
        p.egg_pokes = 0;
        p.feeds = 4;
        p.plays = 1;
        p.pokes = 9;
        p.cleans = 2;
        p.hunger_zero_since = 123;
        p.joy_mistake = true;
        let text = pet_serialize(&p);
        let q = pet_parse(&text).expect("save parses");
        assert_eq!(q.gen, 3);
        assert_eq!(q.stage, STAGE_BABY);
        assert!(!q.dead);
        assert_eq!(q.blood, BLOOD_BOMBAY);
        assert_eq!(q.born_at, now);
        assert_eq!(q.stage_at, p.stage_at);
        assert_eq!(q.last_seen, now);
        assert!(q.hunger > 2.344 && q.hunger < 2.346);
        assert_eq!(q.joy, 1.5);
        assert_eq!(q.bond, 12);
        assert_eq!(q.care_stage, 5);
        assert_eq!(q.mistakes, 2);
        assert_eq!(q.weight, 7);
        assert_eq!(q.poops, 2);
        assert_eq!(q.poops_due, 1);
        assert_eq!(q.poop_due_at, p.poop_due_at);
        assert_eq!(q.feeds, 4);
        assert_eq!(q.plays, 1);
        assert_eq!(q.pokes, 9);
        assert_eq!(q.cleans, 2);
        assert_eq!(q.hunger_zero_since, 123);
        assert!(q.joy_mistake && !q.hunger_mistake);
        assert_eq!(pet_serialize(&q), text);
        assert!(pet_parse("hello=world\n").is_none());
        assert!(pet_parse("").is_none());
        let old = pet_parse("dropet=1\nstage=1\ngen=2\n").unwrap();
        assert!(old.stage == STAGE_BABY && old.blood == BLOOD_UNKNOWN);
        let bad = pet_parse("dropet=1\nblood=99\n").unwrap();
        assert_eq!(bad.blood, BLOOD_UNKNOWN);
        let loose = pet_parse("dropet=1\nstage=9\nhunger_m=-500\nweight=0\n").unwrap();
        assert_eq!(loose.stage, STAGE_ADULT);
        assert_eq!(loose.hunger, 0.0);
        assert_eq!(loose.weight, 1);
        let adult = pet_parse("dropet=1\nstage=4\nform=0\nmistakes=7\n").unwrap();
        assert!(adult.stage == STAGE_ADULT && adult.form == FORM_CURDLE);
    }

    #[test]
    fn hatch_rolls_blood_and_keeps_forced_type() {
        let now = 7_000_000;
        let mut p = pet_new(now, 1);
        assert_eq!(p.blood, BLOOD_UNKNOWN);
        hatch(&mut p, now);
        assert!(p.blood < BLOOD_COUNT);
        let mut q = pet_new(now + 1, 1);
        q.blood = BLOOD_RH_NULL;
        hatch(&mut q, now + 1);
        assert_eq!(q.blood, BLOOD_RH_NULL);
        let mut r = pet_new(now + 2, 1);
        let _ = pet_advance(&mut r, now + 2 + HATCH_AGE, 1.0);
        assert!(r.stage == STAGE_BABY && r.blood < BLOOD_COUNT);
        let e2 = pet_new_egg(now + 3, &q);
        assert!(e2.stage == STAGE_EGG && e2.blood == BLOOD_UNKNOWN);
    }
}
