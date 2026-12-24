//! CLI flag parsing and config for the native dropet hosts.

use dropet_core::blood::{blood_parse, BLOOD_UNKNOWN};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub const USAGE: &str = "\
dropet 0.1.0 - a tiny blood-drop desktop pet that grows as you care for it

USAGE:
  dropet [OPTIONS]

PET:
  f / 1          feed a blood-cell morsel (refused when the belly reads 4 hearts)
  p / 2          play the orb game: press SPACE (or p / click) while the orb glows in
                 the upper arc; 3 hits win a joy heart and some bond
  SPACE / 3 / x  poke: bond + a bounce (3 quick pokes annoy it; poking hatches the egg)
  c / 4          wash the ledge (cleans poop)
  n              start a new egg when the drop has dried out
  q / Esc / ^C   quit

OPTIONS:
  --demo         scripted 48 s showcase loop (egg -> baby -> child -> teen -> adults -> sleep)
  --at SECS      with --demo or --shot: timeline position (for a still or a pinned state)
  --shot PATH    render one frame to a PNG and exit (with --demo: the showcase; else live pet)
  --scale N      PNG / composition scale for --shot (default 4)
  --status       print the pet's current state and evolution progress, then exit
  --reset        start a fresh egg (bumps the generation) and save it
  --save PATH    use this save file instead of ~/.local/share/dropet/pet.save (or $XDG_DATA_HOME)
                 (or DROPET_SAVE)
  --sleep        force the drop to be asleep (for screenshots at the wrong time of day)
  --awake        force the drop to stay awake (ignore the 23:00-06:59 sleep schedule)
  --blood TYPE   hatch as this blood type: O+, A+, B+, AB+, O-, A-, B-, AB- (common) or
                 Bombay/Oh, Vel/Vel-negative, Rh-null/Rh0 (rare). Default: weighted random
                 rolled when the egg hatches (the type sets the drop's shade and HUD code)
  --sound        terminal mode: short bell blips on actions, hatches and evolutions
  --mute         silence terminal blips (also honours DROPET_SOUND=0)
  --borderless   window mode only: borderless override-redirect overlay at the top-left
                 (mouse only: double-click the top-right HUD corner to quit)
  --mode MODE    auto | kitty | halfblock (default auto: active Kitty probe or half-blocks)
  --fps N        10..30 (default 20)
  --doctor       print terminal/pet diagnostics and exit
  --version      print version and exit
  --help, -h     print this help and exit

HOW IT GROWS:
  Egg -> Baby -> Child -> Teen -> Adult. Every stage needs both real elapsed time AND care
  (feeding +2, poking +1, washing +1 per poop, play +1 per orb hit). A session reaches Child
  in ~2 minutes and an adult form in ~30-40 minutes; the pet keeps aging in real time while
  the app is closed. Adult form follows lifetime care quality: 0-1 care mistakes -> SANGUINE
  (crowned Blood drop), 2-4 -> CLOT (chubby blob), 5+ -> CURDLE (jaggy glitch drop).

BLOOD TYPES:
  Every egg hatches as one of 11 blood types, in shades loosely weighted like human blood
  groups: O+ 38.5%, A+ 35%, B+ 8.4%, AB+ 3.4%, O- 5.2%, A- 3.1%, B- 0.9%, AB- 0.5%, plus
  the rare phenotypes Bombay (Oh, emerald, 2.8%), Vel-negative (Vel, magenta, 1.4%) and
  Rh-null golden blood (Rh0, gold, 0.8%). Rare types total 5% and get a RARE toast + chime.
  The type is rolled once at hatch, saved, shown in the HUD, and tints the whole drop.

  Hunger drains 1 heart / 30 min and joy 1 heart / 40 min while awake (1/4 speed asleep
  23:00-06:59). A meter empty for 8 min is a care mistake. Both empty for 12 h and the drop
  dries out; any interaction then starts a new egg one generation on.";

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub mode: String,
    pub fps: u64,
    pub demo: bool,
    pub has_at: bool,
    pub at: f64,
    pub shot: String,
    pub shot_scale: u64,
    pub reset: bool,
    pub status: bool,
    pub doctor: bool,
    pub help: bool,
    pub version: bool,
    pub sleep: bool,
    pub awake: bool,
    pub blood: u8,
    pub sound: bool,
    pub mute: bool,
    pub borderless: bool,
    pub save_arg: String,
    pub parse_error: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            mode: "auto".into(),
            fps: 20,
            demo: false,
            has_at: false,
            at: 0.0,
            shot: String::new(),
            shot_scale: 4,
            reset: false,
            status: false,
            doctor: false,
            help: false,
            version: false,
            sleep: false,
            awake: false,
            blood: BLOOD_UNKNOWN,
            sound: false,
            mute: false,
            borderless: false,
            save_arg: String::new(),
            parse_error: String::new(),
        }
    }
}

impl AppConfig {
    fn set_error(&mut self, msg: impl Into<String>) {
        if self.parse_error.is_empty() {
            self.parse_error = msg.into();
        }
    }
}

/// Parses CLI args. `sound_env` is the raw `DROPET_SOUND` value (for deterministic tests).
/// `--flag=value` and `--flag value` are both accepted.
pub fn parse_args(args: &[String], sound_env: Option<&str>) -> AppConfig {
    let mut cfg = AppConfig::default();
    let mut i = 0usize;
    while i < args.len() {
        let raw = &args[i];
        let mut key: &str = raw;
        let mut inline_val: &str = "";
        let mut has_inline = false;
        if let Some(p) = raw.find('=') {
            if p > 0 && raw.starts_with("--") {
                key = &raw[..p];
                inline_val = &raw[p + 1..];
                has_inline = true;
            }
        }
        // flags without values
        match key {
            "--help" | "-h" => {
                cfg.help = true;
                i += 1;
                continue;
            }
            "--version" => {
                cfg.version = true;
                i += 1;
                continue;
            }
            "--demo" => {
                cfg.demo = true;
                i += 1;
                continue;
            }
            "--reset" => {
                cfg.reset = true;
                i += 1;
                continue;
            }
            "--status" => {
                cfg.status = true;
                i += 1;
                continue;
            }
            "--doctor" => {
                cfg.doctor = true;
                i += 1;
                continue;
            }
            "--sleep" => {
                cfg.sleep = true;
                i += 1;
                continue;
            }
            "--awake" => {
                cfg.awake = true;
                i += 1;
                continue;
            }
            "--sound" => {
                cfg.sound = true;
                i += 1;
                continue;
            }
            "--mute" => {
                cfg.mute = true;
                i += 1;
                continue;
            }
            "--borderless" => {
                cfg.borderless = true;
                i += 1;
                continue;
            }
            _ => {}
        }
        // flags with values
        let needs_val = matches!(
            key,
            "--mode" | "--fps" | "--at" | "--shot" | "--scale" | "--save" | "--blood"
        );
        if needs_val {
            let mut val = inline_val;
            if !has_inline {
                if i + 1 >= args.len() {
                    cfg.set_error(format!("missing value for {key}"));
                    i += 1;
                    continue;
                }
                val = &args[i + 1];
                i += 1;
            }
            match key {
                "--mode" => {
                    let m = val.trim().to_ascii_lowercase();
                    if m == "auto" || m == "kitty" || m == "halfblock" {
                        cfg.mode = m;
                    } else {
                        cfg.set_error(format!(
                            "mode must be auto, kitty or halfblock (got '{val}')"
                        ));
                    }
                }
                "--fps" => {
                    let v = val.trim().parse::<u64>().unwrap_or(999);
                    if !(10..=30).contains(&v) {
                        cfg.set_error(format!("fps must be between 10 and 30 (got '{val}')"));
                    } else {
                        cfg.fps = v;
                    }
                }
                "--at" => {
                    let v = val.trim().parse::<f64>().unwrap_or(-999.0);
                    if !(0.0..=100000.0).contains(&v) {
                        cfg.set_error(format!(
                            "at needs a non-negative number of seconds (got '{val}')"
                        ));
                    } else {
                        cfg.at = v;
                        cfg.has_at = true;
                    }
                }
                "--shot" => {
                    if val.is_empty() {
                        cfg.set_error("--shot needs a file path");
                    } else {
                        cfg.shot = val.to_string();
                    }
                }
                "--scale" => {
                    let v = val.trim().parse::<u64>().unwrap_or(999);
                    if !(1..=12).contains(&v) {
                        cfg.set_error(format!(
                            "scale must be between 1 and 12 (got '{val}')"
                        ));
                    } else {
                        cfg.shot_scale = v;
                    }
                }
                "--save" => {
                    if val.is_empty() {
                        cfg.set_error("--save needs a path");
                    } else {
                        cfg.save_arg = val.to_string();
                    }
                }
                "--blood" => match blood_parse(val) {
                    Some(b) => cfg.blood = b,
                    None => cfg.set_error(format!(
                        "blood must be O+, A+, B+, AB+, O-, A-, B-, AB-, Bombay/Oh, Vel or Rh-null (got '{val}')"
                    )),
                },
                _ => {}
            }
            i += 1;
            continue;
        }
        cfg.set_error(format!("unknown option '{raw}'"));
        i += 1;
    }
    if cfg.sleep && cfg.awake && cfg.parse_error.is_empty() {
        cfg.parse_error = "--sleep and --awake cannot be combined".into();
    }
    if cfg.sound && cfg.mute && cfg.parse_error.is_empty() {
        cfg.parse_error = "--sound and --mute cannot be combined".into();
    }
    if !cfg.sound && !cfg.mute {
        if let Some(env_s) = sound_env {
            let es = env_s.trim().to_ascii_lowercase();
            if matches!(es.as_str(), "1" | "on" | "true" | "yes") {
                cfg.sound = true;
            }
        }
    }
    cfg
}

/// Reads the process arguments and `DROPET_SOUND`, returning the parsed config.
pub fn load_config() -> AppConfig {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env = std::env::var("DROPET_SOUND").ok();
    parse_args(&args, env.as_deref())
}

/// Default save location: `DROPET_SAVE`, else `$XDG_DATA_HOME/dropet/pet.save`, else
/// `$HOME/.local/share/dropet/pet.save`.
pub fn default_save_path() -> String {
    if let Ok(p) = std::env::var("DROPET_SAVE") {
        if !p.is_empty() {
            return p;
        }
    }
    let base = match std::env::var("XDG_DATA_HOME") {
        Ok(x) if !x.is_empty() => format!("{x}/dropet"),
        _ => {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
            format!("{home}/.local/share/dropet")
        }
    };
    format!("{base}/pet.save")
}

pub fn save_path_for(cfg: &AppConfig) -> String {
    if !cfg.save_arg.is_empty() {
        cfg.save_arg.clone()
    } else {
        default_save_path()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dropet_core::blood::{BLOOD_BOMBAY, BLOOD_O_NEG, BLOOD_RH_NULL};

    fn p(args: &[&str]) -> AppConfig {
        parse_args(
            &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            None,
        )
    }

    #[test]
    fn defaults_every_flag_equals_form_and_errors() {
        let cfg0 = p(&[]);
        assert!(cfg0.parse_error.is_empty());
        assert!(cfg0.mode == "auto" && cfg0.fps == 20 && cfg0.shot_scale == 4);
        assert!(!cfg0.demo && !cfg0.reset && !cfg0.status && !cfg0.sleep && !cfg0.awake);
        let cfg1 = p(&[
            "--demo",
            "--at",
            "13.5",
            "--fps=30",
            "--scale",
            "2",
            "--mode",
            "KITTY",
            "--save",
            "/tmp/x.save",
        ]);
        assert!(cfg1.parse_error.is_empty());
        assert!(cfg1.demo && cfg1.has_at && cfg1.at == 13.5);
        assert!(cfg1.fps == 30 && cfg1.shot_scale == 2 && cfg1.mode == "kitty");
        assert_eq!(cfg1.save_arg, "/tmp/x.save");
        let cfg2 = p(&["--shot", "/tmp/a.png", "--at=4.25", "--sleep"]);
        assert!(
            cfg2.parse_error.is_empty()
                && cfg2.shot == "/tmp/a.png"
                && cfg2.has_at
                && cfg2.at == 4.25
                && cfg2.sleep
                && !cfg2.awake
        );
        let cfg3 = p(&["--awake", "--status", "--reset", "--borderless"]);
        assert!(
            cfg3.parse_error.is_empty()
                && cfg3.awake
                && cfg3.status
                && cfg3.reset
                && cfg3.borderless
        );
        let cfg13 = p(&["--status"]);
        assert!(!cfg13.borderless);
        for bad in [
            vec!["--bogus"],
            vec!["--fps"],
            vec!["--fps", "99"],
            vec!["--mode", "weird"],
            vec!["--sleep", "--awake"],
            vec!["--scale", "0"],
            vec!["--at", "-3"],
            vec!["--shot"],
            vec!["--blood", "plasma"],
            vec!["--blood"],
            vec!["--sound", "--mute"],
        ] {
            assert!(!p(&bad).parse_error.is_empty(), "{bad:?}");
        }
        let cfg12 = p(&["--help"]);
        assert!(cfg12.help);
        let cfg14 = p(&["--blood", "bombay", "--sound", "--reset"]);
        assert!(
            cfg14.parse_error.is_empty()
                && cfg14.blood == BLOOD_BOMBAY
                && cfg14.sound
                && !cfg14.mute
        );
        let cfg15 = p(&["--blood=Rh-null", "--mute"]);
        assert!(
            cfg15.parse_error.is_empty()
                && cfg15.blood == BLOOD_RH_NULL
                && cfg15.mute
                && !cfg15.sound
        );
        let cfg19 = p(&["--blood", "O-"]);
        assert!(cfg19.parse_error.is_empty() && cfg19.blood == BLOOD_O_NEG);
        // env fallback is overridden by explicit --mute/--sound
        let env_cfg = parse_args(&[], Some("1"));
        assert!(env_cfg.sound);
        let env_muted = parse_args(&["--mute".to_string()], Some("true"));
        assert!(!env_muted.sound);
    }
}
