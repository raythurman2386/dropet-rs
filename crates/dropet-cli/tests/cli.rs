//! End-to-end CLI tests: flags, save/status/reset, PNG shots and pixel parity with the
//! committed reference frames.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use dropet_render::png::decode_png_rgb;

static SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let p =
            std::env::temp_dir().join(format!("dropet-rs-test-{tag}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_dropet")
}

fn run(args: &[&str]) -> std::process::Output {
    Command::new(bin()).args(args).output().expect("run dropet")
}

fn golden(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../dropet-render/tests/golden")
        .join(name)
}

#[test]
fn version_help_and_usage_errors() {
    let out = run(&["--version"]);
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "0.1.0");
    let out = run(&["--help"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("--blood TYPE"));
    assert!(text.contains("BLOOD TYPES"));
    assert!(text.contains("--sound"));
    let out = run(&["--bogus"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown option"));
    let out = run(&["--sound", "--mute"]);
    assert_eq!(out.status.code(), Some(2));
    let out = run(&["--blood", "plasma"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("blood must be"));
}

#[test]
fn reset_status_reports_forced_blood_and_bumps_generation_once() {
    let tmp = TempDir::new("reset");
    let save = tmp.path().join("pet.save");
    let sp = save.to_str().unwrap();
    let out = run(&[
        "--reset", "--save", sp, "--blood", "Bombay", "--status", "--awake",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("generation 1  EGG"), "{text}");
    assert!(text.contains("blood: not rolled yet"), "{text}");
    let saved = fs::read_to_string(&save).unwrap();
    assert!(saved.contains("gen=1\n"), "{saved}");
    assert!(saved.contains("blood=8\n"), "{saved}");
    assert!(saved.contains("stage=0\n"), "{saved}");
    // A second --reset --status bumps the generation exactly once (no double reset bug).
    let out = run(&["--reset", "--save", sp, "--status", "--awake"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("generation 2  EGG"), "{text}");
    let saved = fs::read_to_string(&save).unwrap();
    assert!(saved.contains("gen=2\n"), "{saved}");
    // Status reports the rare line once the egg has hatched (edit stage/hatch fields).
    let hatched = saved
        .replace("stage=0\n", "stage=1\n")
        .replace("blood=255\n", "blood=8\n");
    fs::write(&save, hatched).unwrap();
    let out = run(&["--save", sp, "--status", "--awake"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("BABY"), "{text}");
    assert!(text.contains("blood: BOMBAY (Oh) - RARE"), "{text}");
}

#[test]
fn demo_shots_match_reference_pixels() {
    let tmp = TempDir::new("shots");
    let cases: &[(&[&str], &str)] = &[
        (
            &[
                "--demo", "--at", "2.9", "--blood", "Rh-null", "--scale", "2",
            ],
            "scale2_rhnull_hatch.png",
        ),
        (
            &[
                "--demo", "--at", "25.0", "--blood", "Rh-null", "--scale", "1",
            ],
            "rhnull_sanguine.png",
        ),
        (
            &["--demo", "--at", "5.7", "--blood", "Bombay", "--scale", "1"],
            "bombay_baby.png",
        ),
        (
            &[
                "--demo", "--at", "39.0", "--blood", "Rh-null", "--scale", "1",
            ],
            "rhnull_curdle.png",
        ),
        (&["--demo", "--at", "2.58", "--scale", "1"], "t_02_58.png"),
        (&["--demo", "--at", "5.90", "--scale", "1"], "t_05_90.png"),
        (&["--demo", "--at", "14.75", "--scale", "1"], "t_14_75.png"),
        (&["--demo", "--at", "46.00", "--scale", "1"], "t_46_00.png"),
    ];
    for (i, (args, golden_name)) in cases.iter().enumerate() {
        let out_png = tmp.path().join(format!("shot{i}.png"));
        let mut full: Vec<&str> = args.to_vec();
        let out_s = out_png.to_str().unwrap();
        full.extend_from_slice(&["--shot", out_s]);
        let out = run(&full);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let got = fs::read(&out_png).unwrap();
        let (gw, gh, gpix) = decode_png_rgb(&got).unwrap();
        let want_bytes = fs::read(golden(golden_name)).unwrap();
        let (ww, wh, wpix) = decode_png_rgb(&want_bytes).unwrap();
        assert_eq!((gw, gh), (ww, wh), "{golden_name}");
        assert_eq!(gpix, wpix, "pixels differ from {golden_name}");
    }
    // A vintage save without a blood key loads as an egg/unknown save and shots cleanly.
    let save = tmp.path().join("old.save");
    fs::write(&save, "dropet=1\nv=1\ngen=4\nstage=1\nblood=9\n").unwrap();
    let out_png = tmp.path().join("live.png");
    let out = run(&[
        "--save",
        save.to_str().unwrap(),
        "--awake",
        "--shot",
        out_png.to_str().unwrap(),
    ]);
    assert!(out.status.success());
    let (w, h, _) = decode_png_rgb(&fs::read(&out_png).unwrap()).unwrap();
    assert_eq!((w, h), (480, 320)); // default scale 4
}

#[test]
fn doctor_and_status_without_save_work() {
    let tmp = TempDir::new("doctor");
    let save = tmp.path().join("none.save");
    let out = run(&["--doctor", "--save", save.to_str().unwrap(), "--awake"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("0.1.0 doctor"), "{text}");
    assert!(text.contains("stdout tty: false"), "{text}");
    assert!(text.contains("no save yet"), "{text}");
    let out = run(&["--status", "--save", save.to_str().unwrap(), "--awake"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("no save at"), "{text}");
    assert!(text.contains("blood: not rolled yet"), "{text}");
    assert!(save.exists());
    // shot write failure returns non-zero with a clear message
    let out = run(&["--demo", "--shot", "/nonexistent-dir-dropet/x.png"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("cannot write"));
}
