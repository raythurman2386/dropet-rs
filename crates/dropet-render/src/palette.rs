//! Body palettes for the classic Blood drop, the eleven blood types, and the care forms.

use dropet_core::blood::*;

use crate::color::col_lerp;

// ---- scene palette (Blood red #dc1f3a from blood-lang.org, night inks) --------------------
pub const INK: u32 = 0x0b0710;
pub const SCENE_TOP: u32 = 0x0c0714;
pub const SCENE_BOT: u32 = 0x1a0c17;
pub const HALO_RED: u32 = 0x3a101d;
pub const FLOOR_TOP: u32 = 0x1e0e1c;
pub const FLOOR_DARK: u32 = 0x120811;
pub const FLOOR_LINE: u32 = 0x3a1b2f;
pub const FLOOR_GLINT: u32 = 0x50253d;

// ---- HUD / bar ----------------------------------------------------------------------------
pub const HUD_BG: u32 = 0x0e0814;
pub const HUD_LINE: u32 = 0x2a1324;
pub const HUD_TEXT: u32 = 0xeedbe7;
pub const HUD_DIM: u32 = 0x7d6279;
pub const BAR_TRACK: u32 = 0x231222;
pub const HEART_HUNGER: u32 = 0xff3b55;
pub const HEART_HUNGER_EMPTY: u32 = 0x3a1526;
pub const HEART_JOY: u32 = 0x2ad4c8;
pub const HEART_JOY_EMPTY: u32 = 0x123634;
pub const GOLD: u32 = 0xffcf5a;
pub const GOLD_HI: u32 = 0xfff0a8;
pub const GOLD_DARK: u32 = 0x6e420b;
pub const TEAL: u32 = 0x2ad4c8;
pub const TEAL_CORE: u32 = 0xd6fffb;
pub const TEAL_DARK: u32 = 0x12605a;
pub const ROSE: u32 = 0xff5b86;
pub const ROSE_HI: u32 = 0xffb3c4;
pub const WHITE_EYE: u32 = 0xf6f0ff;
pub const TOAST_SHADOW: u32 = 0x160811;
pub const TOAST_TEXT: u32 = 0xf6e9f2;
pub const TOAST_GOLD: u32 = 0xffcf5a;
pub const TOAST_TEAL: u32 = 0x6cf0e4;
pub const TOAST_RED: u32 = 0xff7d92;
pub const BAR_BG: u32 = 0x1a0e20;
pub const BAR_LINE: u32 = 0x3a1c30;
pub const BAR_LABEL: u32 = 0xe6d3e3;
pub const BAR_DIM: u32 = 0x7a6577;
pub const BAR_HI: u32 = 0x2a1630;

// ---- body palettes ------------------------------------------------------------------------
pub const BLOOD: u32 = 0xdc1f3a;
pub const BLOOD_HI: u32 = 0xff7d92;
pub const BLOOD_GLINT: u32 = 0xffe3e8;
pub const BLOOD_SHADE: u32 = 0x9a1228;
pub const BLOOD_OUTLINE: u32 = 0x36060f;

pub const MOUTH_DARK: u32 = 0x400814;
pub const TONGUE: u32 = 0xff7d92;
pub const TOOTH: u32 = 0xfff3f6;
pub const TEAR: u32 = 0x8fe3ff;
pub const MOULD: u32 = 0x8fa86a;
pub const SMOKE: u32 = 0x5f4b62;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pal {
    pub base: u32,
    pub hi: u32,
    pub glint: u32,
    pub shade: u32,
    pub outline: u32,
}

/// One hue family per blood type: the eight ABO/Rh standards run red -> vermilion -> blue ->
/// violet (Rh-negative in deeper shades), and the three rare phenotypes get their own jewel
/// colours (Bombay emerald, Vel-negative magenta, Rh-null "golden blood").
pub fn pal_blood(blood: u8) -> Pal {
    match blood {
        BLOOD_A_POS => Pal {
            base: 0xe8442a,
            hi: 0xff9a7a,
            glint: 0xffe8df,
            shade: 0xa82a16,
            outline: 0x3a0d06,
        },
        BLOOD_B_POS => Pal {
            base: 0x2f6fe8,
            hi: 0x87b4ff,
            glint: 0xe4f0ff,
            shade: 0x1a44a8,
            outline: 0x081638,
        },
        BLOOD_AB_POS => Pal {
            base: 0x8a45e0,
            hi: 0xc79bff,
            glint: 0xf0e4ff,
            shade: 0x57269c,
            outline: 0x1c0a38,
        },
        BLOOD_O_NEG => Pal {
            base: 0xa81733,
            hi: 0xe25a70,
            glint: 0xffd6dd,
            shade: 0x6a0c20,
            outline: 0x22040a,
        },
        BLOOD_A_NEG => Pal {
            base: 0xb8331f,
            hi: 0xe9856c,
            glint: 0xffe0d6,
            shade: 0x741c10,
            outline: 0x280803,
        },
        BLOOD_B_NEG => Pal {
            base: 0x1f4cb3,
            hi: 0x6f98f0,
            glint: 0xd9e6ff,
            shade: 0x112b74,
            outline: 0x050c24,
        },
        BLOOD_AB_NEG => Pal {
            base: 0x6330b0,
            hi: 0xa57ce8,
            glint: 0xe6d8ff,
            shade: 0x3e1a78,
            outline: 0x14062c,
        },
        BLOOD_BOMBAY => Pal {
            base: 0x10a878,
            hi: 0x5fe3b8,
            glint: 0xe2fff5,
            shade: 0x07644a,
            outline: 0x02261b,
        },
        BLOOD_VEL => Pal {
            base: 0xd93a8c,
            hi: 0xff8fc6,
            glint: 0xffe3f2,
            shade: 0x8f1a58,
            outline: 0x31081e,
        },
        BLOOD_RH_NULL => Pal {
            base: 0xe8a51c,
            hi: 0xffd778,
            glint: 0xfff6d8,
            shade: 0xa06a08,
            outline: 0x382303,
        },
        // O+ (and any unknown id): the classic Blood red
        _ => Pal {
            base: BLOOD,
            hi: BLOOD_HI,
            glint: BLOOD_GLINT,
            shade: BLOOD_SHADE,
            outline: BLOOD_OUTLINE,
        },
    }
}

pub fn pal_for(stage: u8, form: u8, blood: u8) -> Pal {
    let b = pal_blood(blood);
    if stage == STAGE_ADULT && form == FORM_SANGUINE {
        Pal {
            base: col_lerp(b.base, 0xffffff, 0.04),
            hi: col_lerp(b.hi, 0xffffff, 0.12),
            glint: col_lerp(b.glint, 0xffffff, 0.2),
            shade: b.shade,
            outline: b.outline,
        }
    } else if stage == STAGE_ADULT && form == FORM_CLOT {
        Pal {
            base: col_lerp(b.base, 0xffffff, 0.08),
            hi: col_lerp(b.hi, 0xffffff, 0.15),
            glint: b.glint,
            shade: col_lerp(b.shade, 0x000000, 0.05),
            outline: b.outline,
        }
    } else if stage == STAGE_ADULT && form == FORM_CURDLE {
        let grey = 0x6b5c62u32;
        Pal {
            base: col_lerp(b.base, grey, 0.46),
            hi: col_lerp(b.hi, grey, 0.48),
            glint: col_lerp(b.glint, grey, 0.5),
            shade: col_lerp(b.shade, 0x1c1418, 0.4),
            outline: col_lerp(b.outline, 0x140d10, 0.4),
        }
    } else {
        b
    }
}

pub fn pal_dead() -> Pal {
    Pal {
        base: 0x5a4a55,
        hi: 0x7d6c76,
        glint: 0x8f8089,
        shade: 0x3a2e37,
        outline: 0x1c1419,
    }
}

pub fn pal_lerp(a: Pal, b: Pal, u: f64) -> Pal {
    Pal {
        base: col_lerp(a.base, b.base, u),
        hi: col_lerp(a.hi, b.hi, u),
        glint: col_lerp(a.glint, b.glint, u),
        shade: col_lerp(a.shade, b.shade, u),
        outline: col_lerp(a.outline, b.outline, u),
    }
}
