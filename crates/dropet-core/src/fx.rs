//! Shared action ids and transient animation anchors (`PetFx`) used by simulation and art.

// ---- action buttons (bottom bar) ----------------------------------------------------------
pub const ACT_NONE: u8 = 0;
pub const ACT_FEED: u8 = 1;
pub const ACT_PLAY: u8 = 2;
pub const ACT_POKE: u8 = 3;
pub const ACT_CLEAN: u8 = 4;
pub const ACT_SWING: u8 = 5;
pub const ACT_NEW: u8 = 6;

// ---- animation lengths (seconds on the `t` clock) ----------------------------------------
pub const POKE_SECS: f64 = 0.62;
pub const HATCH_SECS: f64 = 0.9;
pub const EVOLVE_SECS: f64 = 1.5;
pub const FEED_FLY: f64 = 0.5;
pub const FEED_TOTAL: f64 = 1.8;
pub const CLEAN_SECS: f64 = 0.8;
pub const TOAST_SECS: f64 = 2.0;
pub const ORBIT_BURST_SECS: f64 = 3.0;

/// Transient animation anchors. Everything defaults to "inactive/old" so a fresh pet
/// renders calm.
#[derive(Clone, Debug)]
pub struct PetFx {
    pub t: f64,
    /// Stage progress 0..1 (from `pet.stage_progress`).
    pub progress: f64,
    pub poke_at: f64,
    pub annoyed_until: f64,
    pub feed_at: f64,
    pub feed_ok: bool,
    pub play_start: f64,
    pub play_end: f64,
    pub play_hits: u32,
    pub hit_at: f64,
    pub hit_ok: bool,
    pub play_win: bool,
    pub clean_at: f64,
    pub clean_had: u8,
    pub hatch_at: f64,
    pub evolve_at: f64,
    pub evolve_from: u8,
    pub evolve_from_form: u8,
    pub evolve_to: u8,
    pub orbit_at: f64,
    pub toast: String,
    pub toast_at: f64,
    /// 0 paper, 1 gold, 2 teal, 3 red.
    pub toast_kind: u8,
    /// Pointer offset from the pet, `-1..1`.
    pub gaze_x: f64,
    pub gaze_y: f64,
    pub gaze_live: bool,
    pub dead_at: f64,
}

impl Default for PetFx {
    fn default() -> Self {
        Self {
            t: 0.0,
            progress: 0.0,
            poke_at: -100.0,
            annoyed_until: -100.0,
            feed_at: -100.0,
            feed_ok: true,
            play_start: -100.0,
            play_end: -100.0,
            play_hits: 0,
            hit_at: -100.0,
            hit_ok: false,
            play_win: false,
            clean_at: -100.0,
            clean_had: 0,
            hatch_at: -100.0,
            evolve_at: -100.0,
            evolve_from: 0,
            evolve_from_form: 0,
            evolve_to: 0,
            orbit_at: -100.0,
            toast: String::new(),
            toast_at: -100.0,
            toast_kind: 0,
            gaze_x: 0.0,
            gaze_y: 0.0,
            gaze_live: false,
            dead_at: -100.0,
        }
    }
}

/// Shortcut for building an fx block with its clock already set.
pub fn fx_at(t: f64) -> PetFx {
    PetFx {
        t,
        ..Default::default()
    }
}

pub fn clamp01(t: f64) -> f64 {
    t.clamp(0.0, 1.0)
}

pub fn smooth(t: f64) -> f64 {
    let x = clamp01(t);
    x * x * (3.0 - 2.0 * x)
}

pub fn lerp_f(a: f64, b: f64, u: f64) -> f64 {
    a + (b - a) * u
}

/// Clamp helper shared by hosts.
pub fn clamp_f(x: f64, lo: f64, hi: f64) -> f64 {
    x.clamp(lo, hi)
}

/// Returns the play orb's pixel position for the current time.
pub fn play_orb_pos(t: f64, play_start: f64) -> (f64, f64) {
    let ang = (t - play_start) / crate::pet::PLAY_ORBIT_SECS * std::f64::consts::TAU
        + std::f64::consts::PI;
    let x = 60.0 + 40.0 * ang.cos();
    let y = 41.0 + 14.5 * ang.sin();
    (x, y)
}

/// The orb glows and counts as hittable while it is in the upper arc of its orbit.
pub fn orb_in_strike(x: f64, y: f64) -> bool {
    let _ = x;
    y < 39.5
}
