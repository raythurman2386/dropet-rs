//! WebAssembly export surface for dropet: a thin C ABI over the shared runtime and renderer.
//!
//! Built as a `cdylib` for `wasm32-unknown-unknown` with zero imports. The JS host in `web/`
//! only copies RGBA pixels to a canvas, forwards pointer/keyboard input, stores the save text
//! in `localStorage` and synthesises Web Audio blips from `pet_take_sfx` bits.

use std::alloc::{alloc, dealloc, Layout};
use std::sync::Mutex;

use dropet_core::blood::*;
use dropet_core::demo::*;
use dropet_core::fx::*;
use dropet_core::pet::*;
use dropet_core::rt::*;
use dropet_render::art::{button_hit, render_frame};
use dropet_render::canvas::{can_new, Canvas, H, W};

struct WebState {
    demo: bool,
    demo_last_t: f64,
    rt: Runtime,
    canvas: Canvas,
}

// Handle table instead of raw pointers: invalid handles are harmless and close frees memory.
static HANDLES: Mutex<Vec<Option<WebState>>> = Mutex::new(Vec::new());

fn with_state<R>(handle: u64, default: R, f: impl FnOnce(&mut WebState) -> R) -> R {
    if handle == 0 {
        return default;
    }
    let mut handles = HANDLES.lock().unwrap_or_else(|e| e.into_inner());
    let idx = (handle - 1) as usize;
    match handles.get_mut(idx).and_then(|slot| slot.as_mut()) {
        Some(s) => f(s),
        None => default,
    }
}

fn web_pet_from_bytes(save: &[u8], now: i64) -> PetState {
    let parsed = std::str::from_utf8(save).ok().and_then(pet_parse);
    let mut p = match &parsed {
        Some(v) => v.clone(),
        None => pet_new(now, 1),
    };
    if parsed.is_some() {
        // Offline catch-up at the 24h average sleep-drain factor, same as the native apps.
        let _ = pet_advance(&mut p, now, SLEEP_AVG_FACTOR);
    }
    p
}

fn web_is_sleeping(p: &PetState, hour: i64) -> bool {
    if p.dead || p.stage == STAGE_EGG {
        return false;
    }
    sleep_hour(hour)
}

// ---------------------------------------------------------------------------
// wasm allocator exports
// ---------------------------------------------------------------------------

#[no_mangle]
pub extern "C" fn dropet_alloc(size: usize) -> *mut u8 {
    let layout = Layout::from_size_align(size.max(1), 8).expect("valid layout");
    unsafe { alloc(layout) }
}

/// # Safety
/// `ptr` must come from `dropet_alloc(size)` and not be freed twice.
#[no_mangle]
pub unsafe extern "C" fn dropet_free(ptr: *mut u8, size: usize) {
    if !ptr.is_null() {
        let layout = Layout::from_size_align(size.max(1), 8).expect("valid layout");
        dealloc(ptr, layout);
    }
}

// ---------------------------------------------------------------------------
// pet_* exports
// ---------------------------------------------------------------------------

/// # Safety
/// `save_ptr` must be null or point to `save_len` readable bytes (valid until return).
#[no_mangle]
pub unsafe extern "C" fn pet_open(
    save_ptr: *const u8,
    save_len: usize,
    now: i64,
    hour: i64,
    demo: bool,
) -> u64 {
    let save: &[u8] = if save_ptr.is_null() || save_len == 0 {
        &[]
    } else {
        std::slice::from_raw_parts(save_ptr, save_len)
    };
    let p = web_pet_from_bytes(save, now);
    let mut rt = rt_new(p);
    let sl = if demo {
        false
    } else {
        web_is_sleeping(&rt.pet, hour)
    };
    rt.sleeping = sl;
    rt.sleeping_prev = sl;
    rt.fx.t = 0.0;
    rt.fx.progress = stage_progress(&rt.pet, now);
    let state = WebState {
        demo,
        demo_last_t: 0.0,
        rt,
        canvas: can_new(),
    };
    let mut handles = HANDLES.lock().unwrap_or_else(|e| e.into_inner());
    let idx = handles.len();
    handles.push(Some(state));
    (idx + 1) as u64
}

#[no_mangle]
pub extern "C" fn pet_close(handle: u64) -> bool {
    if handle == 0 {
        return false;
    }
    let mut handles = HANDLES.lock().unwrap_or_else(|e| e.into_inner());
    let idx = (handle - 1) as usize;
    match handles.get_mut(idx) {
        Some(slot) if slot.is_some() => {
            *slot = None;
            true
        }
        _ => false,
    }
}

#[no_mangle]
pub extern "C" fn pet_set_demo(handle: u64, demo: bool) -> bool {
    with_state(handle, false, |s| {
        if demo != s.demo {
            s.rt.sfx = 0;
            s.demo_last_t = 0.0;
        }
        s.demo = demo;
        true
    })
}

#[no_mangle]
pub extern "C" fn pet_step(handle: u64, now: i64, t: f64, hour: i64) -> u32 {
    with_state(handle, 0, |s| {
        if s.demo {
            // Demo mode has no runtime tick; surface the scripted timeline's blips instead.
            let bits = demo_sfx_between(s.demo_last_t, t);
            s.rt.sfx |= bits;
            s.demo_last_t = t;
            return 0;
        }
        let sl = web_is_sleeping(&s.rt.pet, hour);
        s.rt.sleeping = sl;
        let dirty = rt_tick(&mut s.rt, now, t, sl);
        if dirty {
            1
        } else {
            0
        }
    })
}

/// Returns and clears the sound-effect event bits raised since the last call.
#[no_mangle]
pub extern "C" fn pet_take_sfx(handle: u64) -> u32 {
    with_state(handle, 0, |s| rt_take_sfx(&mut s.rt))
}

/// Renders the current frame into `out` as 120*80*4 RGBA bytes (alpha 255).
///
/// # Safety
/// `out_ptr` must point to at least `out_len` writable bytes.
#[no_mangle]
pub unsafe extern "C" fn pet_render(
    handle: u64,
    _now: i64,
    t: f64,
    out_ptr: *mut u8,
    out_len: usize,
) -> u32 {
    if out_ptr.is_null() {
        return 0;
    }
    with_state(handle, 0, |s| {
        if s.demo {
            let (p, fx, sl) = demo_view(t);
            render_frame(&mut s.canvas, &p, &fx, sl);
        } else {
            render_frame(&mut s.canvas, &s.rt.pet, &s.rt.fx, s.rt.sleeping);
        }
        let need = W * H * 4;
        if out_len < need {
            return 0;
        }
        let out = std::slice::from_raw_parts_mut(out_ptr, out_len);
        for (i, &col) in s.canvas.px.iter().enumerate() {
            let o = i * 4;
            out[o] = ((col >> 16) & 255) as u8;
            out[o + 1] = ((col >> 8) & 255) as u8;
            out[o + 2] = (col & 255) as u8;
            out[o + 3] = 255;
        }
        need as u32
    })
}

/// A click at logical canvas coordinates (cx in 0..120, cy in 0..80). Returns 1 when state
/// changed (save needed), 0 otherwise.
#[no_mangle]
pub extern "C" fn pet_click(handle: u64, cx: f32, cy: f32, now: i64) -> u32 {
    with_state(handle, 0, |s| {
        if s.demo {
            return 0;
        }
        if s.rt.pet.dead {
            let changed = rt_act(&mut s.rt, ACT_POKE, now);
            return if changed { 1 } else { 0 };
        }
        let b = button_hit(cx as f64, cy as f64);
        let act = if b != 0 {
            b
        } else if cy < 67.0 {
            if s.rt.play_active {
                ACT_SWING
            } else {
                ACT_POKE
            }
        } else {
            return 0;
        };
        let changed = rt_act(&mut s.rt, act, now);
        if changed {
            1
        } else {
            0
        }
    })
}

#[no_mangle]
pub extern "C" fn pet_gaze(handle: u64, cx: f32, cy: f32, inside: bool) -> bool {
    with_state(handle, false, |s| {
        if s.demo {
            return false;
        }
        if inside && (13.0..67.0).contains(&cy) {
            let dx = ((cx as f64 - 60.0) / 30.0).clamp(-1.0, 1.0);
            let dy = ((cy as f64 - 39.0) / 21.0).clamp(-1.0, 1.0);
            rt_set_gaze(&mut s.rt, dx, dy, true);
        } else {
            rt_set_gaze(&mut s.rt, 0.0, 0.0, false);
        }
        true
    })
}

/// Writes the save text into `out`, returns the byte count (0 if unavailable).
///
/// # Safety
/// `out_ptr` must point to at least `out_len` writable bytes.
#[no_mangle]
pub unsafe extern "C" fn pet_save_text(handle: u64, out_ptr: *mut u8, out_len: usize) -> u32 {
    if out_ptr.is_null() {
        return 0;
    }
    with_state(handle, 0, |s| {
        if s.demo {
            return 0;
        }
        let txt = pet_serialize(&s.rt.pet);
        let n = txt.len();
        if out_len < n {
            return 0;
        }
        let out = std::slice::from_raw_parts_mut(out_ptr, out_len);
        out[..n].copy_from_slice(txt.as_bytes());
        n as u32
    })
}

/// Starts a fresh egg (generation +1), like `--reset`.
#[no_mangle]
pub extern "C" fn pet_reset(handle: u64, now: i64) -> u32 {
    with_state(handle, 0, |s| {
        s.demo = false;
        rt_reset_egg(&mut s.rt, now);
        1
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_render_click_save_reset_roundtrip() {
        std::env::set_var("TZ", "UTC");
        let now = 1_800_000_000i64;
        let h = unsafe { pet_open(std::ptr::null(), 0, now, 12, false) };
        assert!(h > 0);
        let mut out = vec![0u8; W * H * 4];
        let n = unsafe { pet_render(h, now, 0.0, out.as_mut_ptr(), out.len()) };
        assert_eq!(n, (W * H * 4) as u32);
        assert_eq!(pet_click(h, 60.0, 34.0, now), 0); // first poke: egg cracks, state unchanged
        let _ = pet_take_sfx(h);
        assert_eq!(pet_click(h, 60.0, 34.0, now), 0);
        assert_eq!(pet_click(h, 60.0, 34.0, now), 1); // third poke hatches
        assert_ne!(pet_take_sfx(h) & SFX_HATCH, 0);
        let mut txt = vec![0u8; 4096];
        let sn = unsafe { pet_save_text(h, txt.as_mut_ptr(), txt.len()) } as usize;
        let saved = std::str::from_utf8(&txt[..sn]).unwrap();
        let p = pet_parse(saved).unwrap();
        assert_eq!(p.stage, STAGE_BABY);
        assert!(p.blood < BLOOD_COUNT);
        assert!(pet_set_demo(h, true));
        assert_eq!(pet_click(h, 60.0, 34.0, now), 0);
        assert!(pet_set_demo(h, false));
        assert_eq!(pet_reset(h, now + 1), 1);
        let sn = unsafe { pet_save_text(h, txt.as_mut_ptr(), txt.len()) } as usize;
        let p = pet_parse(std::str::from_utf8(&txt[..sn]).unwrap()).unwrap();
        assert_eq!(p.stage, STAGE_EGG);
        assert_eq!(p.gen, 2);
        assert!(pet_close(h));
        assert!(!pet_close(h));
    }

    #[test]
    fn invalid_handles_are_safe() {
        assert_eq!(pet_step(0, 0, 0.0, 0), 0);
        assert_eq!(pet_take_sfx(999), 0);
        assert!(!pet_set_demo(0, true));
        unsafe {
            assert_eq!(pet_save_text(0, std::ptr::null_mut(), 0), 0);
        }
        assert_eq!(pet_reset(0, 0), 0);
    }

    #[test]
    fn demo_mode_emits_scripted_sfx() {
        let h = unsafe { pet_open(std::ptr::null(), 0, 1_800_000_000, 12, true) };
        let _ = pet_step(h, 1_800_000_000, 2.4, 12);
        let _ = pet_take_sfx(h);
        let _ = pet_step(h, 1_800_000_000, 2.6, 12);
        assert_eq!(pet_take_sfx(h), SFX_HATCH);
        assert!(pet_set_demo(h, false));
        assert!(pet_close(h));
    }
}
