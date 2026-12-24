//! Pure-Rust PTY integration tests: half-block live loop, Kitty probe + graphics handshake,
//! and an interactive 3-poke hatch with `--sound` BEL blips.

use std::ffi::CStr;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::FromRawFd;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static SEQ: AtomicU64 = AtomicU64::new(0);

struct Pty {
    master: File,
    slave: File,
}

impl Pty {
    fn new(cols: u16, rows: u16, xpix: u16, ypix: u16) -> Self {
        unsafe {
            let m = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY);
            assert!(m >= 0, "posix_openpt failed");
            assert_eq!(libc::grantpt(m), 0, "grantpt failed");
            assert_eq!(libc::unlockpt(m), 0, "unlockpt failed");
            let name_ptr = libc::ptsname(m);
            assert!(!name_ptr.is_null(), "ptsname failed");
            let name = CStr::from_ptr(name_ptr).to_str().unwrap().to_string();
            let s = libc::open(
                std::ffi::CString::new(name).unwrap().as_ptr(),
                libc::O_RDWR | libc::O_NOCTTY,
            );
            assert!(s >= 0, "open pty slave failed");
            let mut ws: libc::winsize = std::mem::zeroed();
            ws.ws_col = cols;
            ws.ws_row = rows;
            ws.ws_xpixel = xpix;
            ws.ws_ypixel = ypix;
            assert_eq!(
                libc::ioctl(s, libc::TIOCSWINSZ, &ws),
                0,
                "TIOCSWINSZ failed"
            );
            // Non-blocking master so reads never hang the test.
            let flags = libc::fcntl(m, libc::F_GETFL);
            assert!(flags >= 0);
            assert_eq!(libc::fcntl(m, libc::F_SETFL, flags | libc::O_NONBLOCK), 0);
            Self {
                master: File::from_raw_fd(m),
                slave: File::from_raw_fd(s),
            }
        }
    }

    fn spawn(&mut self, args: &[&str]) -> Child {
        let stdin = self.slave.try_clone().unwrap();
        let stdout = self.slave.try_clone().unwrap();
        let stderr = self.slave.try_clone().unwrap();
        Command::new(env!("CARGO_BIN_EXE_dropet"))
            .args(args)
            .stdin(Stdio::from(stdin))
            .stdout(Stdio::from(stdout))
            .stderr(Stdio::from(stderr))
            .spawn()
            .expect("spawn dropet under pty")
    }

    fn send(&mut self, bytes: &[u8]) {
        self.master.write_all(bytes).unwrap();
        self.master.flush().unwrap();
    }

    /// Reads whatever is available, appending to `out`; returns bytes read (0 on EAGAIN/EOF).
    fn drain(&mut self, out: &mut Vec<u8>) -> usize {
        let mut total = 0;
        let mut chunk = [0u8; 8192];
        loop {
            match self.master.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    out.extend_from_slice(&chunk[..n]);
                    total += n;
                }
                Err(_) => break,
            }
        }
        total
    }

    /// Waits until `out` contains `needle`, draining output; returns false on timeout.
    fn wait_for(&mut self, out: &mut Vec<u8>, needle: &[u8], timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            self.drain(out);
            if out.windows(needle.len()).any(|w| w == needle) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        out.windows(needle.len()).any(|w| w == needle)
    }

    /// Waits for exit while draining output (prevents the child blocking on a full PTY).
    fn wait_exit(
        &mut self,
        child: &mut Child,
        timeout: Duration,
        out: &mut Vec<u8>,
    ) -> std::process::ExitStatus {
        let deadline = Instant::now() + timeout;
        loop {
            self.drain(out);
            if let Some(s) = child.try_wait().unwrap() {
                // Pick up the final bytes (alt-screen leave, cursor restore).
                let flush_until = Instant::now() + Duration::from_millis(120);
                while Instant::now() < flush_until {
                    let n = self.drain(out);
                    if n == 0 {
                        std::thread::sleep(Duration::from_millis(8));
                    }
                }
                return s;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("child did not exit within {timeout:?}");
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    }
}

fn temp_save(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("dropet-rs-pty-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir.join("pet.save")
}

#[test]
fn halfblock_demo_renders_glyphs_and_restores_terminal() {
    let mut pty = Pty::new(100, 36, 800, 576);
    let mut child = pty.spawn(&["--demo", "--mode", "halfblock", "--fps", "10", "--mute"]);
    let mut out = Vec::new();
    let glyph = [0xe2u8, 0x96, 0x80];
    assert!(
        pty.wait_for(&mut out, &glyph, Duration::from_secs(8)),
        "no half-block glyphs; got {} bytes: {:?}",
        out.len(),
        String::from_utf8_lossy(&out[..out.len().min(200)])
    );
    assert!(out.windows(7).any(|w| w == b"\x1b[?1049"));
    pty.send(b"q");
    let status = pty.wait_exit(&mut child, Duration::from_secs(6), &mut out);
    assert!(status.success(), "exit status {status:?}");
    assert!(
        out.windows(8).any(|w| w == b"\x1b[?1049l"),
        "did not leave alt screen"
    );
    assert!(
        out.windows(6).any(|w| w == b"\x1b[?25h"),
        "did not restore cursor"
    );
}

#[test]
fn kitty_probe_handshake_and_png_frames() {
    let mut pty = Pty::new(120, 40, 1200, 800);
    let mut child = pty.spawn(&["--demo", "--mode", "auto", "--fps", "10", "--mute"]);
    let mut out = Vec::new();
    assert!(
        pty.wait_for(&mut out, b"\x1b_Gi=31", Duration::from_secs(6)),
        "kitty probe was not sent"
    );
    pty.send(b"\x1b_Gi=31;OK\x1b\\");
    assert!(
        pty.wait_for(&mut out, b"\x1b_Ga=T", Duration::from_secs(8)),
        "no kitty graphics frame after probe reply; got {} bytes",
        out.len()
    );
    assert!(
        out.windows(7).any(|w| w == b"iVBORw0"),
        "kitty frame is not a PNG payload"
    );
    pty.send(b"q");
    let status = pty.wait_exit(&mut child, Duration::from_secs(6), &mut out);
    assert!(status.success());
    assert!(out.windows(8).any(|w| w == b"\x1b[?1049l"));
    assert!(
        out.windows(10).any(|w| w == b"\x1b_Ga=d,d=A"),
        "kitty image not deleted on exit"
    );
}

#[test]
fn interactive_pokes_hatch_a_rare_egg_with_sound_bells() {
    let save = temp_save("hatch");
    let sp = save.to_str().unwrap().to_string();
    let mut pty = Pty::new(100, 36, 800, 576);
    let mut child = pty.spawn(&[
        "--mode",
        "halfblock",
        "--fps",
        "10",
        "--awake",
        "--sound",
        "--blood",
        "Bombay",
        "--save",
        &sp,
    ]);
    let mut out = Vec::new();
    let glyph = [0xe2u8, 0x96, 0x80];
    assert!(pty.wait_for(&mut out, &glyph, Duration::from_secs(8)));
    // Three spaced pokes hatch the egg; hatch bits + rare bits produce BEL blips.
    for _ in 0..3 {
        pty.send(b" ");
        std::thread::sleep(Duration::from_millis(180));
        pty.drain(&mut out);
    }
    assert!(
        pty.wait_for(&mut out, b"\x07", Duration::from_secs(5)),
        "no BEL blip on hatch"
    );
    // Let the periodic save / final save write; q triggers the final save.
    std::thread::sleep(Duration::from_millis(250));
    pty.send(b"q");
    let status = pty.wait_exit(&mut child, Duration::from_secs(6), &mut out);
    assert!(status.success());
    let saved = fs::read_to_string(&save).expect("save file written");
    assert!(saved.contains("stage=1\n"), "egg did not hatch:\n{saved}");
    assert!(
        saved.contains("blood=8\n"),
        "forced Bombay type was not kept:\n{saved}"
    );
    let _ = fs::remove_dir_all(save.parent().unwrap());
}

#[test]
fn auto_mode_falls_back_to_halfblock_when_probe_is_unanswered() {
    let mut pty = Pty::new(100, 36, 800, 576);
    let mut child = pty.spawn(&["--demo", "--mode", "auto", "--fps", "10", "--mute"]);
    let mut out = Vec::new();
    // Don't answer the probe; after ~350ms it should pick half-blocks and render.
    let glyph = [0xe2u8, 0x96, 0x80];
    assert!(pty.wait_for(&mut out, b"\x1b_Gi=31", Duration::from_secs(5)));
    assert!(
        pty.wait_for(&mut out, &glyph, Duration::from_secs(6)),
        "did not fall back to half-block output"
    );
    assert!(
        !out.windows(7).any(|w| w == b"\x1b_Ga=T"),
        "kitty frame despite no reply"
    );
    pty.send(b"q");
    let status = pty.wait_exit(&mut child, Duration::from_secs(6), &mut out);
    assert!(status.success());
}
