//! Deterministic helpers and the eleven blood types (rolled once when an egg hatches).

/// SplitMix64 finalizer (wrapping arithmetic by design).
pub fn mix64(z_in: u64) -> u64 {
    let z = z_in.wrapping_add(0x9e3779b97f4a7c15);
    let z2 = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    let z3 = (z2 ^ (z2 >> 27)).wrapping_mul(0x94d049bb133111eb);
    z3 ^ (z3 >> 31)
}

pub fn hash1(a: u64) -> u64 {
    mix64(a)
}

pub fn hash2(a: u64, b: u64) -> u64 {
    mix64(a ^ (mix64(b) >> 1))
}

pub fn hash3(a: u64, b: u64, c: u64) -> u64 {
    mix64(a ^ (mix64(b) ^ (mix64(c) << 1)))
}

/// Uniform in `[0, 1)`.
pub fn hash01(a: u64, b: u64) -> f64 {
    (hash2(a, b) >> 11) as f64 / 9007199254740992.0
}

/// Uniform integer in `[0, n)`.
pub fn hash_below(a: u64, b: u64, n: u64) -> u64 {
    if n == 0 {
        0
    } else {
        hash2(a, b) % n
    }
}

/// Fractional part of a double (same as Blood's `x - floor(x)`).
pub fn fract(x: f64) -> f64 {
    x - x.floor()
}

// ---- stages (Tamagotchi P1: egg -> baby -> child -> teen -> adult) -----------------------
pub const STAGE_EGG: u8 = 0;
pub const STAGE_BABY: u8 = 1;
pub const STAGE_CHILD: u8 = 2;
pub const STAGE_TEEN: u8 = 3;
pub const STAGE_ADULT: u8 = 4;

// ---- adult forms chosen by lifetime care quality -----------------------------------------
pub const FORM_NONE: u8 = 0;
pub const FORM_SANGUINE: u8 = 1; // good care (Blood-logo drop + crown)
pub const FORM_CLOT: u8 = 2; // normal care (chubby blob)
pub const FORM_CURDLE: u8 = 3; // poor care (jaggy cloud)

// ---- blood types (rolled once, when the egg hatches) -------------------------------------
/// Unhatched / unset. Any value outside `0..BLOOD_COUNT-1` is treated as "roll at hatch".
pub const BLOOD_UNKNOWN: u8 = 255;
pub const BLOOD_O_POS: u8 = 0;
pub const BLOOD_A_POS: u8 = 1;
pub const BLOOD_B_POS: u8 = 2;
pub const BLOOD_AB_POS: u8 = 3;
pub const BLOOD_O_NEG: u8 = 4;
pub const BLOOD_A_NEG: u8 = 5;
pub const BLOOD_B_NEG: u8 = 6;
pub const BLOOD_AB_NEG: u8 = 7;
pub const BLOOD_BOMBAY: u8 = 8; // Oh phenotype, "Bombay blood"
pub const BLOOD_VEL: u8 = 9; // Vel-negative
pub const BLOOD_RH_NULL: u8 = 10; // Rh-null, the "golden blood"
pub const BLOOD_COUNT: u8 = 11;

/// Short HUD/CLI code for a blood type.
pub fn blood_code(b: u8) -> &'static str {
    match b {
        BLOOD_O_POS => "O+",
        BLOOD_A_POS => "A+",
        BLOOD_B_POS => "B+",
        BLOOD_AB_POS => "AB+",
        BLOOD_O_NEG => "O-",
        BLOOD_A_NEG => "A-",
        BLOOD_B_NEG => "B-",
        BLOOD_AB_NEG => "AB-",
        BLOOD_BOMBAY => "Oh",
        BLOOD_VEL => "Vel",
        BLOOD_RH_NULL => "Rh0",
        _ => "?",
    }
}

pub fn blood_name(b: u8) -> &'static str {
    match b {
        BLOOD_O_POS => "O POSITIVE",
        BLOOD_A_POS => "A POSITIVE",
        BLOOD_B_POS => "B POSITIVE",
        BLOOD_AB_POS => "AB POSITIVE",
        BLOOD_O_NEG => "O NEGATIVE",
        BLOOD_A_NEG => "A NEGATIVE",
        BLOOD_B_NEG => "B NEGATIVE",
        BLOOD_AB_NEG => "AB NEGATIVE",
        BLOOD_BOMBAY => "BOMBAY",
        BLOOD_VEL => "VEL-NEGATIVE",
        BLOOD_RH_NULL => "RH-NULL",
        _ => "UNKNOWN",
    }
}

/// The three rare phenotypes that hatch far less often than the eight ABO/Rh standards.
pub fn blood_is_rare(b: u8) -> bool {
    (BLOOD_BOMBAY..BLOOD_COUNT).contains(&b)
}

/// Hatch weights out of 1000. Loosely modelled on human ABO/Rh distributions with the
/// ultra-rare phenotypes boosted so a virtual pet can hatch one: rare total = 50/1000 (5%).
pub fn blood_weight(b: u8) -> u64 {
    match b {
        BLOOD_O_POS => 385,
        BLOOD_A_POS => 350,
        BLOOD_B_POS => 84,
        BLOOD_AB_POS => 34,
        BLOOD_O_NEG => 52,
        BLOOD_A_NEG => 31,
        BLOOD_B_NEG => 9,
        BLOOD_AB_NEG => 5,
        BLOOD_BOMBAY => 28,
        BLOOD_VEL => 14,
        BLOOD_RH_NULL => 8,
        _ => 0,
    }
}

pub fn blood_total_weight() -> u64 {
    (0..BLOOD_COUNT).map(blood_weight).sum()
}

/// Deterministic weighted roll from a 64-bit seed.
pub fn blood_roll(seed: u64) -> u8 {
    let total = blood_total_weight();
    if total == 0 {
        return BLOOD_O_POS;
    }
    let bucket = hash2(seed, 0xb100d5eed) % total;
    let mut acc = 0u64;
    let mut i = 0u8;
    while i < BLOOD_COUNT {
        acc += blood_weight(i);
        if bucket < acc {
            return i;
        }
        i += 1;
    }
    BLOOD_O_POS
}

/// Parses a CLI `--blood` value: codes (`B+`, `Oh`, `Vel`, `Rh0`) or friendly names.
pub fn blood_parse(text: &str) -> Option<u8> {
    let t = text.trim().to_ascii_uppercase();
    if t.is_empty() {
        return None;
    }
    match t.as_str() {
        "O+" | "O POSITIVE" | "O_POS" | "OPOS" => Some(BLOOD_O_POS),
        "A+" | "A POSITIVE" | "A_POS" | "APOS" => Some(BLOOD_A_POS),
        "B+" | "B POSITIVE" | "B_POS" | "BPOS" => Some(BLOOD_B_POS),
        "AB+" | "AB POSITIVE" | "AB_POS" | "ABPOS" => Some(BLOOD_AB_POS),
        "O-" | "O NEGATIVE" | "O_NEG" | "ONEG" => Some(BLOOD_O_NEG),
        "A-" | "A NEGATIVE" | "A_NEG" | "ANEG" => Some(BLOOD_A_NEG),
        "B-" | "B NEGATIVE" | "B_NEG" | "BNEG" => Some(BLOOD_B_NEG),
        "AB-" | "AB NEGATIVE" | "AB_NEG" | "ABNEG" => Some(BLOOD_AB_NEG),
        "OH" | "O_H" | "BOMBAY" | "BOMBAY BLOOD" => Some(BLOOD_BOMBAY),
        "VEL" | "VEL-" | "VEL NEGATIVE" | "VEL-NEGATIVE" | "VEL_NEGATIVE" | "VELNEG" => {
            Some(BLOOD_VEL)
        }
        "RH0" | "RH-NULL" | "RHNULL" | "RH NULL" | "RH_NULL" | "GOLDEN" | "GOLDEN BLOOD" => {
            Some(BLOOD_RH_NULL)
        }
        _ => None,
    }
}

/// Toast shown when an egg opens: common types announce their code, rare ones shout RARE.
pub fn hatch_toast_text(b: u8) -> String {
    if blood_is_rare(b) {
        format!("RARE {}!", blood_name(b))
    } else {
        format!("{} HATCHED!", blood_code(b))
    }
}

/// Toast colour kind (0 paper, 1 gold, 2 teal, 3 red).
pub fn hatch_toast_kind(b: u8) -> u8 {
    if blood_is_rare(b) {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_are_deterministic() {
        assert_ne!(mix64(0), 0);
        assert!((0.0..1.0).contains(&hash01(1, 2)));
        assert_eq!(hash01(1, 2), hash01(1, 2));
        assert!(hash_below(3, 4, 10) < 10);
        assert_eq!(fract(2.25), 0.25);
        assert_eq!(fract(-0.25), 0.75);
    }

    #[test]
    fn blood_weights_rarity_and_aliases() {
        assert_eq!(blood_total_weight(), 1000);
        assert_eq!(blood_weight(BLOOD_O_POS), 385);
        assert_eq!(blood_weight(BLOOD_A_POS), 350);
        let rare_w =
            blood_weight(BLOOD_BOMBAY) + blood_weight(BLOOD_VEL) + blood_weight(BLOOD_RH_NULL);
        assert_eq!(rare_w, 50);
        for i in 0..BLOOD_COUNT {
            assert!(blood_weight(i) > 0);
            assert!(!blood_code(i).is_empty());
            assert_ne!(blood_name(i), "UNKNOWN");
        }
        assert!(!blood_is_rare(BLOOD_O_POS) && !blood_is_rare(BLOOD_AB_NEG));
        assert!(
            blood_is_rare(BLOOD_BOMBAY) && blood_is_rare(BLOOD_VEL) && blood_is_rare(BLOOD_RH_NULL)
        );
        assert_eq!(blood_code(BLOOD_BOMBAY), "Oh");
        assert_eq!(blood_code(BLOOD_VEL), "Vel");
        assert_eq!(blood_code(BLOOD_RH_NULL), "Rh0");
        assert_eq!(hatch_toast_text(BLOOD_B_POS), "B+ HATCHED!");
        assert_eq!(hatch_toast_kind(BLOOD_B_POS), 0);
        assert_eq!(hatch_toast_text(BLOOD_BOMBAY), "RARE BOMBAY!");
        assert_eq!(hatch_toast_kind(BLOOD_BOMBAY), 1);
    }

    #[test]
    fn blood_roll_distribution_matches_weights() {
        assert_eq!(blood_roll(123456789), blood_roll(123456789));
        let mut counts = [0u64; 11];
        let mut rare = 0u64;
        for n in 0..10000u64 {
            let b = blood_roll(n) as usize;
            counts[b] += 1;
            if blood_is_rare(b as u8) {
                rare += 1;
            }
        }
        assert!(counts[0] > counts[1] && counts[1] > counts[2] && counts[2] > counts[3]);
        assert!(counts[0] > 3300 && counts[0] < 4400);
        assert!(counts[7] < 130);
        assert!(rare > 350 && rare < 650);
        assert!(counts.iter().all(|&c| c > 0));
    }

    #[test]
    fn blood_parse_aliases() {
        assert_eq!(blood_parse("O+"), Some(BLOOD_O_POS));
        assert_eq!(blood_parse("b+"), Some(BLOOD_B_POS));
        assert_eq!(blood_parse(" AB NEGATIVE "), Some(BLOOD_AB_NEG));
        assert_eq!(blood_parse("bombay"), Some(BLOOD_BOMBAY));
        assert_eq!(blood_parse("Vel-negative"), Some(BLOOD_VEL));
        assert_eq!(blood_parse("Rh-null"), Some(BLOOD_RH_NULL));
        assert_eq!(blood_parse("golden blood"), Some(BLOOD_RH_NULL));
        assert_eq!(blood_parse("plasma"), None);
        assert_eq!(blood_parse(""), None);
    }
}
