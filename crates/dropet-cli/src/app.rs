//! Host-agnostic app services for native dropet builds: wall time, save files, offline
//! catch-up, `--status`, `--shot`, `--doctor`, and the top-level CLI entry.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{Local, TimeZone};
use dropet_core::blood::*;
use dropet_core::demo::*;
use dropet_core::pet::*;
use dropet_core::rt::*;
use dropet_render::art::render_frame;
use dropet_render::canvas::can_new;
use dropet_render::png::png_encode_canvas;

use crate::config::{save_path_for, AppConfig, USAGE, VERSION};

// ---------------------------------------------------------------------------
// time helpers
// ---------------------------------------------------------------------------

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Local timezone offset east of UTC in seconds for the given unix time.
pub fn local_offset_secs(now: i64) -> i64 {
    Local
        .timestamp_opt(now, 0)
        .single()
        .map(|dt| dt.offset().local_minus_utc() as i64)
        .unwrap_or(0)
}

/// Whether the pet should be asleep now (23:00-06:59 local), honouring `--sleep`/`--awake`.
pub fn sleeping_at(p: &PetState, now: i64, force_sleep: bool, force_awake: bool) -> bool {
    if force_sleep {
        return true;
    }
    if force_awake {
        return false;
    }
    if p.dead || p.stage == STAGE_EGG {
        return false;
    }
    let hour = local_hour_of(now + local_offset_secs(now));
    sleep_hour(hour)
}

// ---------------------------------------------------------------------------
// save file
// ---------------------------------------------------------------------------

pub fn pet_load_file(path: &str) -> Option<PetState> {
    let content = fs::read_to_string(path).ok()?;
    pet_parse(&content)
}

pub fn pet_save_file(path: &str, p: &PetState) -> bool {
    if let Some(parent) = Path::new(path).parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = format!("{path}.tmp");
    let text = pet_serialize(p);
    if fs::write(&tmp, text).is_err() {
        return false;
    }
    fs::rename(&tmp, path).is_ok()
}

/// Loads the saved pet (or makes a fresh egg) and applies offline ageing/drain/hatching.
/// Returns `(pet, existed)`.
pub fn load_pet_live(cfg: &AppConfig, path: &str, now: i64) -> (PetState, bool) {
    let existed = pet_load_file(path);
    let had = existed.is_some();
    if cfg.reset {
        let mut fresh = match existed {
            Some(old) => pet_new_egg(now, &old),
            None => pet_new(now, 1),
        };
        if cfg.blood < BLOOD_COUNT {
            fresh.blood = cfg.blood;
        }
        let _ = pet_save_file(path, &fresh);
        return (fresh, true);
    }
    let mut p = existed.unwrap_or_else(|| pet_new(now, 1));
    // --blood forces the type for a new or still-unhatched egg (before offline ageing can
    // hatch it); an already-hatched pet keeps the type it rolled.
    if cfg.blood < BLOOD_COUNT && ((p.stage == STAGE_EGG && p.blood == BLOOD_UNKNOWN) || !had) {
        p.blood = cfg.blood;
    }
    if had {
        // Offline catch-up uses the 24h average sleep-drain factor.
        let _ = pet_advance(&mut p, now, SLEEP_AVG_FACTOR);
    } else {
        let _ = pet_save_file(path, &p);
    }
    (p, had)
}

// ---------------------------------------------------------------------------
// --status
// ---------------------------------------------------------------------------

fn print_status(cfg: &AppConfig, now: i64, path: &str, p: &PetState, had: bool) -> u8 {
    if !had {
        println!("no save at {path} - started a new egg");
    }
    let sleep = sleeping_at(p, now, cfg.sleep, cfg.awake);
    let stage_word = pet_label(p);
    let need_c = care_needed(p.stage);
    let prog_pct = (stage_progress(p, now) * 100.0).round() as i64;
    let state_word = if p.dead {
        "dried out"
    } else if sleep {
        "asleep"
    } else {
        "awake"
    };
    println!(
        "dropet {VERSION}  generation {}  {}  ({})",
        p.gen, stage_word, state_word
    );
    println!(
        "  hunger {}/4  joy {}/4  weight {}  poops {}",
        hearts_shown(p.hunger),
        hearts_shown(p.joy),
        p.weight,
        p.poops
    );
    println!(
        "  bond {}  care this stage {}/{}  care mistakes {}  progress {}%",
        p.bond, p.care_stage, need_c, p.mistakes, prog_pct
    );
    if p.stage == STAGE_EGG || p.blood >= BLOOD_COUNT {
        println!("  blood: not rolled yet (hatches as one of 11 types; --blood TYPE forces one)");
    } else if blood_is_rare(p.blood) {
        println!(
            "  blood: {} ({}) - RARE",
            blood_name(p.blood),
            blood_code(p.blood)
        );
    } else {
        println!("  blood: {} ({})", blood_name(p.blood), blood_code(p.blood));
    }
    println!(
        "  age {}  pokes {}  feeds {}  plays {}  washes {}",
        fmt_age(now - p.born_at),
        p.pokes,
        p.feeds,
        p.plays,
        p.cleans
    );
    if p.dead {
        println!("  state: DRIED OUT - run with --reset or interact to start a new egg");
    } else if p.stage == STAGE_EGG {
        println!("  next: poke the egg 3x or wait {HATCH_AGE}s to hatch");
    } else if p.stage == STAGE_ADULT {
        println!(
            "  adult form: {} (lifetime care mistakes {})",
            form_name(p.form),
            p.mistakes
        );
    } else {
        let age_left = age_needed(p.stage) - (now - p.stage_at);
        let care_left = need_c.saturating_sub(p.care_stage);
        println!(
            "  next stage needs: age {} more, care {} more",
            fmt_age(if age_left > 0 { age_left } else { 0 }),
            care_left
        );
    }
    println!("  save: {path}");
    0
}

/// `--status`: loads (and applies offline ageing to) the save, then prints its state.
pub fn app_status(cfg: &AppConfig, now: i64) -> u8 {
    let path = save_path_for(cfg);
    let (p, had) = load_pet_live(cfg, &path, now);
    print_status(cfg, now, &path, &p, had)
}

// ---------------------------------------------------------------------------
// --shot
// ---------------------------------------------------------------------------

pub fn app_shot(cfg: &AppConfig, now: i64) -> u8 {
    let mut c = can_new();
    if cfg.demo {
        let at = if cfg.has_at { cfg.at } else { 0.0 };
        let (p, fx, sleeping) = demo_view_blood(at, cfg.blood);
        render_frame(&mut c, &p, &fx, sleeping);
    } else {
        let path = save_path_for(cfg);
        let (p, _had) = load_pet_live(cfg, &path, now);
        let sleep = sleeping_at(&p, now, cfg.sleep, cfg.awake);
        let mut rt = rt_new(p);
        let at0 = if cfg.has_at { cfg.at } else { 0.0 };
        rt.t = at0;
        let _ = rt_tick(&mut rt, now, at0, sleep);
        render_frame(&mut c, &rt.pet, &rt.fx, sleep);
    }
    let png = png_encode_canvas(&c, cfg.shot_scale);
    match fs::write(&cfg.shot, png) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("dropet: cannot write {}: {e}", cfg.shot);
            1
        }
    }
}

// ---------------------------------------------------------------------------
// --doctor
// ---------------------------------------------------------------------------

pub fn app_doctor(cfg: &AppConfig, now: i64) -> u8 {
    let info = crate::terminal::query_tty_size();
    let env_or_unset = |name: &str| match std::env::var(name) {
        Ok(v) if !v.is_empty() => v,
        _ => "(unset)".to_string(),
    };
    println!("{VERSION} doctor");
    println!(
        "  stdout tty: {}   size: {}x{} cells   pixels: {}x{}",
        info.is_tty, info.cols, info.rows, info.xpix, info.ypix
    );
    println!(
        "  TERM={}  COLORTERM={}  KITTY_WINDOW_ID={}  TMUX={}",
        env_or_unset("TERM"),
        env_or_unset("COLORTERM"),
        env_or_unset("KITTY_WINDOW_ID"),
        env_or_unset("TMUX")
    );
    if info.is_tty {
        match crate::terminal::enter_raw() {
            Some(_raw) => {
                let answered = crate::terminal::detect_kitty("auto");
                let rname = if answered { "kitty" } else { "halfblock" };
                println!("  kitty probe answered: {answered}   auto renderer: {rname}");
                let _ = std::io::stdout().flush();
                // _raw drops here, restoring the terminal
            }
            None => {
                println!("  kitty probe: stdin is not a tty (use --shot / --status)");
            }
        }
    }
    let path = save_path_for(cfg);
    let exists = pet_load_file(&path);
    let pet_line = match &exists {
        Some(p) => format!(
            "stage {} gen {} bond {} mistakes {} hunger {}/4 joy {}/4",
            pet_label(p),
            p.gen,
            p.bond,
            p.mistakes,
            hearts_shown(p.hunger),
            hearts_shown(p.joy)
        ),
        None => "no save yet (a new egg will be created)".to_string(),
    };
    let sl = match &exists {
        Some(p) => sleeping_at(p, now, cfg.sleep, cfg.awake),
        None => false,
    };
    println!("  save: {path}");
    println!("  pet: {pet_line}   sleeping now: {sl}");
    0
}

// ---------------------------------------------------------------------------
// entry
// ---------------------------------------------------------------------------

pub fn app_main() -> u8 {
    let cfg = crate::config::load_config();
    if !cfg.parse_error.is_empty() {
        eprintln!("dropet: {}", cfg.parse_error);
        eprintln!("try: dropet --help");
        return 2;
    }
    if cfg.help {
        println!("{USAGE}");
        return 0;
    }
    if cfg.version {
        println!("{VERSION}");
        return 0;
    }
    let now = now_unix();
    if cfg.doctor {
        return app_doctor(&cfg, now);
    }
    if cfg.reset && cfg.shot.is_empty() && !cfg.demo {
        let path = save_path_for(&cfg);
        let old = pet_load_file(&path);
        let mut fresh = match old {
            Some(v) => pet_new_egg(now, &v),
            None => pet_new(now, 1),
        };
        if cfg.blood < BLOOD_COUNT {
            fresh.blood = cfg.blood;
        }
        let _ = pet_save_file(&path, &fresh);
        if cfg.status {
            // Print the fresh egg directly; reloading with cfg.reset would reset twice.
            return print_status(&cfg, now, &path, &fresh, true);
        }
        let extra = if cfg.blood < BLOOD_COUNT {
            format!(" - {}", blood_name(cfg.blood))
        } else {
            String::new()
        };
        eprintln!(
            "dropet: fresh egg (generation {}{extra}) saved to {path}",
            fresh.gen
        );
        return 0;
    }
    if cfg.status {
        return app_status(&cfg, now);
    }
    if !cfg.shot.is_empty() {
        return app_shot(&cfg, now);
    }
    crate::terminal::app_run_ui(cfg)
}
