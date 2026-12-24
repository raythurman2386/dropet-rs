//! Terminal I/O for the native CLI: raw mode, Kitty probe, layout, key decoding, and the
//! real-time half-block / Kitty render loop.

use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use dropet_core::demo::*;
use dropet_core::fx::*;
use dropet_core::rt::*;
use dropet_render::art::render_frame;
use dropet_render::canvas::{can_new, Canvas};
use dropet_render::term::*;

use crate::app::{load_pet_live, now_unix, pet_save_file, sleeping_at};
use crate::config::{save_path_for, AppConfig};
use crate::sound::{ring_bells_bytes, take_and_ring};

#[derive(Clone, Copy, Debug)]
pub struct TtyInfo {
    pub cols: u64,
    pub rows: u64,
    pub xpix: u64,
    pub ypix: u64,
    pub is_tty: bool,
}

impl Default for TtyInfo {
    fn default() -> Self {
        Self {
            cols: 80,
            rows: 24,
            xpix: 0,
            ypix: 0,
            is_tty: false,
        }
    }
}

pub fn query_tty_size() -> TtyInfo {
    unsafe {
        let mut ws: libc::winsize = std::mem::zeroed();
        if libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) == 0
            && ws.ws_col > 0
            && ws.ws_row > 0
        {
            TtyInfo {
                cols: ws.ws_col as u64,
                rows: ws.ws_row as u64,
                xpix: ws.ws_xpixel as u64,
                ypix: ws.ws_ypixel as u64,
                is_tty: true,
            }
        } else {
            TtyInfo::default()
        }
    }
}

/// RAII raw-mode guard: restores the original termios when dropped.
pub struct RawMode {
    orig: libc::termios,
}

impl Drop for RawMode {
    fn drop(&mut self) {
        unsafe {
            libc::tcsetattr(libc::STDIN_FILENO, libc::TCSAFLUSH, &self.orig);
        }
    }
}

pub fn enter_raw() -> Option<RawMode> {
    unsafe {
        let mut t: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(libc::STDIN_FILENO, &mut t) != 0 {
            return None;
        }
        let orig = t;
        libc::cfmakeraw(&mut t);
        if libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &t) != 0 {
            return None;
        }
        Some(RawMode { orig })
    }
}

pub fn write_out(bytes: &[u8]) -> bool {
    let mut out = std::io::stdout().lock();
    out.write_all(bytes).is_ok() && out.flush().is_ok()
}

fn now_mono() -> u64 {
    use std::sync::OnceLock;
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

static SIGNAL_QUIT: AtomicBool = AtomicBool::new(false);

extern "C" fn on_signal(_sig: libc::c_int) {
    SIGNAL_QUIT.store(true, Ordering::Relaxed);
}

fn install_signals() {
    unsafe {
        for sig in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = on_signal as *const () as usize;
            libc::sigemptyset(&mut sa.sa_mask);
            sa.sa_flags = 0;
            libc::sigaction(sig, &sa, std::ptr::null_mut());
        }
    }
}

/// Waits up to `timeout_ms` for stdin to become readable (or a signal to interrupt).
fn poll_stdin(timeout_ms: i32) -> bool {
    let mut pfd = libc::pollfd {
        fd: libc::STDIN_FILENO,
        events: libc::POLLIN,
        revents: 0,
    };
    let r = unsafe { libc::poll(&mut pfd, 1, timeout_ms) };
    r > 0 && (pfd.revents & libc::POLLIN) != 0
}

fn read_stdin(buf: &mut [u8]) -> Option<usize> {
    let n = unsafe {
        libc::read(
            libc::STDIN_FILENO,
            buf.as_mut_ptr() as *mut libc::c_void,
            buf.len(),
        )
    };
    if n >= 0 {
        Some(n as usize)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Kitty probe + layout
// ---------------------------------------------------------------------------

/// Active Kitty graphics probe (only trust an actual reply; env hints leak through tmux/ssh).
pub fn detect_kitty(mode: &str) -> bool {
    if mode == "kitty" {
        return true;
    }
    if mode == "halfblock" {
        return false;
    }
    let _ = write_out(kitty_probe().as_bytes());
    let deadline = now_mono() + 350_000_000u64;
    let mut buf = [0u8; 64];
    while now_mono() < deadline {
        let remain = deadline.saturating_sub(now_mono());
        let ms = remain.div_ceil(1_000_000).min(i32::MAX as u64) as i32;
        if !poll_stdin(ms.max(1)) {
            break;
        }
        match read_stdin(&mut buf) {
            Some(0) | None => break,
            Some(n) => {
                if kitty_reply_ok(&buf[..n]) {
                    return true;
                }
            }
        }
    }
    false
}

#[derive(Clone, Copy, Debug)]
struct Layout {
    kitty: bool,
    k_scale: u64,
    k_cols: u64,
    k_rows: u64,
    k_row0: u64,
    k_col0: u64,
    cols: u64,
    rows: u64,
}

fn compute_layout(kitty: bool, info: TtyInfo) -> Layout {
    let mut l = Layout {
        kitty,
        k_scale: 1,
        k_cols: 24,
        k_rows: 12,
        k_row0: 1,
        k_col0: 1,
        cols: info.cols,
        rows: info.rows,
    };
    if kitty {
        let cw: f64 = if info.xpix > 0 && info.cols > 0 {
            info.xpix as f64 / info.cols as f64
        } else {
            8.0
        };
        let ch: f64 = if info.ypix > 0 && info.rows > 0 {
            info.ypix as f64 / info.rows as f64
        } else {
            16.0
        };
        let avail_w = info.cols as f64 * cw;
        let avail_h = info.rows as f64 * ch;
        // Keep the pet compact: cap at 6x (720x480 px) so a Kitty window isn't poster-sized.
        let mut best: u64 = 1;
        for s in 1..=6u64 {
            if 120.0 * s as f64 <= avail_w + 0.5 && 80.0 * s as f64 <= avail_h + 0.5 {
                best = s;
            }
        }
        let img_w = 120u64 * best;
        let img_h = 80u64 * best;
        let k_cols = if cw >= 1.0 {
            ((img_w as f64 / cw) + 0.5) as u64
        } else {
            0
        };
        let k_rows = if ch >= 1.0 {
            ((img_h as f64 / ch) + 0.5) as u64
        } else {
            0
        };
        let cols_c = k_cols.clamp(1, info.cols);
        let rows_r = k_rows.clamp(1, info.rows);
        l.k_scale = best;
        l.k_cols = cols_c;
        l.k_rows = rows_r;
        l.k_col0 = if info.cols > cols_c {
            (info.cols - cols_c) / 2 + 1
        } else {
            1
        };
        l.k_row0 = if info.rows > rows_r {
            (info.rows - rows_r) / 2 + 1
        } else {
            1
        };
    }
    l
}

// ---------------------------------------------------------------------------
// keys
// ---------------------------------------------------------------------------

#[derive(Default, Clone, Copy, Debug)]
pub struct Keys {
    pub quit: bool,
    pub feed: bool,
    pub play: bool,
    pub poke: bool,
    pub clean: bool,
    pub new_egg: bool,
}

pub fn scan_keys(bytes: &[u8], out: &mut Keys) {
    let n = bytes.len();
    let mut i = 0usize;
    while i < n {
        let b = bytes[i];
        if b == 27 {
            if n == 1 {
                out.quit = true;
                i += 1;
                continue;
            }
            let nx = bytes[i + 1];
            if nx == b'_' {
                // APC (Kitty graphics reply): skip to ST or BEL.
                i += 2;
                while i < n {
                    if bytes[i] == 27 {
                        i += 2;
                        break;
                    }
                    if bytes[i] == 7 {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            if nx == b'[' || nx == b'O' {
                // CSI / SS3: skip through the final byte.
                i += 2;
                while i < n {
                    let cc = bytes[i];
                    i += 1;
                    if (64..=126).contains(&cc) {
                        break;
                    }
                }
                continue;
            }
            i += 1;
            continue;
        }
        if b == b'q' || b == b'Q' || b == 3 {
            out.quit = true;
        } else if b == b'f' || b == b'F' || b == b'1' {
            out.feed = true;
        } else if b == b'p' || b == b'P' || b == b'2' {
            out.play = true;
        } else if b == b' ' || b == b'x' || b == b'X' || b == b'3' {
            out.poke = true;
        } else if b == b'c' || b == b'C' || b == b'4' || b == b'w' || b == b'W' {
            out.clean = true;
        } else if b == b'n' || b == b'N' {
            out.new_egg = true;
        }
        i += 1;
    }
}

/// Writes the bytes that present one rendered frame. Returns false on an output error.
fn present_frame(layout: &Layout, half: &mut HalfScreen, c: &Canvas) -> bool {
    if layout.kitty {
        let bytes = kitty_frame(
            c,
            layout.k_scale,
            layout.k_cols,
            layout.k_rows,
            layout.k_row0,
            layout.k_col0,
        );
        write_out(&bytes)
    } else {
        let g = term_grid(c, layout.cols as usize, layout.rows as usize);
        let bytes = halfblock_render(half, &g);
        if bytes.is_empty() {
            return true;
        }
        write_out(&bytes)
    }
}

// ---------------------------------------------------------------------------
// the real-time terminal loop
// ---------------------------------------------------------------------------

pub fn app_run_ui(cfg: AppConfig) -> u8 {
    let info = query_tty_size();
    if !info.is_tty {
        eprintln!(
            "dropet: stdout is not a terminal; run it in a terminal or use --shot PATH / --status"
        );
        return 1;
    }
    let Some(_raw) = enter_raw() else {
        eprintln!("dropet: cannot switch the terminal to raw mode");
        return 1;
    };
    SIGNAL_QUIT.store(false, Ordering::Relaxed);
    install_signals();
    let kitty = detect_kitty(&cfg.mode);
    let mut layout = compute_layout(kitty, info);
    let mut last_xpix = info.xpix;
    let mut last_ypix = info.ypix;
    let _ = write_out(term_enter(true).as_bytes());

    // ---- live pet state (demo mode never touches it)
    let save_path = save_path_for(&cfg);
    let now0 = now_unix();
    let (pet0, _had0) = load_pet_live(&cfg, &save_path, now0);
    let mut rt = rt_new(pet0);
    let sleeping0 = if cfg.demo {
        false
    } else {
        sleeping_at(&rt.pet, now0, cfg.sleep, cfg.awake)
    };
    rt.sleeping_prev = sleeping0;
    rt.sleeping = sleeping0;
    rt.fx.t = 0.0;
    // `--at` pins the animation clock in live mode (mostly for --shot); normally 0.
    let mut anim: f64 = if cfg.has_at { cfg.at } else { 0.0 };
    let mut need_save = false;
    let mut last_save_ns = now_mono();
    let mut last_sleep_check_ns = now_mono();

    let mut half = half_screen_new();
    let mut canvas = can_new();
    let mut need_render = true;
    let mut quit = false;
    let frame_ns: u64 = 1_000_000_000u64 / cfg.fps;
    let mut next_frame_ns = now_mono();
    let mut last_render_ns = next_frame_ns;
    let mut rc = 0u8;

    while !quit {
        if SIGNAL_QUIT.load(Ordering::Relaxed) {
            break;
        }
        let now_ns = now_mono();
        let timeout_ns: u64 = if now_ns >= next_frame_ns {
            0
        } else {
            (next_frame_ns - now_ns).min(100_000_000)
        };
        let timeout_ms = timeout_ns.div_ceil(1_000_000) as i32;
        if poll_stdin(timeout_ms) {
            let mut buf = [0u8; 64];
            match read_stdin(&mut buf) {
                Some(0) => quit = true,
                Some(n) => {
                    let mut kout = Keys::default();
                    scan_keys(&buf[..n], &mut kout);
                    if kout.quit {
                        quit = true;
                    }
                    if !cfg.demo && !quit {
                        let now_s = now_unix();
                        let mut changed = false;
                        if kout.feed && rt_act(&mut rt, ACT_FEED, now_s) {
                            changed = true;
                        }
                        if kout.play && rt_act(&mut rt, ACT_PLAY, now_s) {
                            changed = true;
                        }
                        if kout.poke && rt_act(&mut rt, ACT_POKE, now_s) {
                            changed = true;
                        }
                        if kout.clean && rt_act(&mut rt, ACT_CLEAN, now_s) {
                            changed = true;
                        }
                        if kout.new_egg {
                            if rt.pet.dead {
                                if rt_act(&mut rt, ACT_POKE, now_s) {
                                    changed = true;
                                }
                            } else {
                                let _ = rt_act(&mut rt, ACT_NEW, now_s);
                            }
                        }
                        if changed {
                            need_save = true;
                        }
                        let bells = take_and_ring(&mut rt, cfg.sound);
                        if !bells.is_empty() {
                            let _ = write_out(&bells);
                        }
                        need_render = true;
                    }
                }
                None => {}
            }
        }
        if quit || SIGNAL_QUIT.load(Ordering::Relaxed) {
            break;
        }

        // terminal resize
        let info_now = query_tty_size();
        if info_now.cols != layout.cols
            || info_now.rows != layout.rows
            || info_now.xpix != last_xpix
            || info_now.ypix != last_ypix
        {
            layout = compute_layout(kitty, info_now);
            last_xpix = info_now.xpix;
            last_ypix = info_now.ypix;
            half_screen_invalidate(&mut half);
            need_render = true;
        }

        let now_f = now_mono();
        let due = now_f >= next_frame_ns;
        if due || need_render {
            let anim_prev = anim;
            if due {
                let dt_ns = now_f.saturating_sub(last_render_ns);
                let dt = (dt_ns as f64 / 1_000_000_000.0).clamp(0.0, 0.12);
                anim += dt;
                last_render_ns = now_f;
                next_frame_ns = now_f + frame_ns;
            }
            if cfg.demo {
                if cfg.sound && due {
                    let bells =
                        ring_bells_bytes(demo_sfx_between_blood(anim_prev, anim, cfg.blood), true);
                    if !bells.is_empty() {
                        let _ = write_out(&bells);
                    }
                }
                let (p_d, fx_d, sl_d) = demo_view_blood(anim, cfg.blood);
                render_frame(&mut canvas, &p_d, &fx_d, sl_d);
            } else {
                let now_s = now_unix();
                if now_f >= last_sleep_check_ns + 500_000_000 {
                    last_sleep_check_ns = now_f;
                    rt.sleeping = sleeping_at(&rt.pet, now_s, cfg.sleep, cfg.awake);
                }
                let sl_now = rt.sleeping;
                let dirty = rt_tick(&mut rt, now_s, anim, sl_now);
                if dirty {
                    need_save = true;
                }
                let bells = take_and_ring(&mut rt, cfg.sound);
                if !bells.is_empty() {
                    let _ = write_out(&bells);
                }
                render_frame(&mut canvas, &rt.pet, &rt.fx, rt.sleeping);
                // periodic save (every 10 s while alive, or immediately after a state change)
                if need_save || now_f >= last_save_ns + 10_000_000_000 {
                    let _ = pet_save_file(&save_path, &rt.pet);
                    need_save = false;
                    last_save_ns = now_f;
                }
            }
            if !present_frame(&layout, &mut half, &canvas) {
                rc = 1;
                quit = true;
            }
            need_render = false;
            if !due {
                last_render_ns = now_f;
            }
        }
    }

    if !cfg.demo {
        let _ = pet_save_file(&save_path, &rt.pet);
    }
    let _ = write_out(term_leave(kitty, true).as_bytes());
    rc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_scanner_decodes_pet_keys_and_skips_terminal_replies() {
        let mut k = Keys::default();
        scan_keys(b"f", &mut k);
        assert!(k.feed && !k.play && !k.poke && !k.clean && !k.quit && !k.new_egg);
        let mut k2 = Keys::default();
        scan_keys(b"p", &mut k2);
        assert!(k2.play);
        let mut k3 = Keys::default();
        scan_keys(b" ", &mut k3);
        assert!(k3.poke);
        let mut k4 = Keys::default();
        scan_keys(b"c", &mut k4);
        assert!(k4.clean);
        let mut k5 = Keys::default();
        scan_keys(b"1234n", &mut k5);
        assert!(k5.feed && k5.play && k5.poke && k5.clean && k5.new_egg);
        let mut k6 = Keys::default();
        scan_keys(b"q", &mut k6);
        assert!(k6.quit);
        let mut k7 = Keys::default();
        scan_keys(b"\x1b", &mut k7);
        assert!(k7.quit);
        // CSI + APC replies must never be read as commands (e.g. the 'c' in a cursor report).
        let mut k8 = Keys::default();
        scan_keys(b"\x1b[?62;c\x1b_Gi=31;OK\x1b\\f", &mut k8);
        assert!(k8.feed && !k8.clean && !k8.quit && !k8.poke && !k8.play);
        let mut k9 = Keys::default();
        scan_keys(b"\x03", &mut k9);
        assert!(k9.quit);
    }

    #[test]
    fn layout_kitty_fits_and_caps_at_six_x() {
        let a = compute_layout(
            true,
            TtyInfo {
                cols: 200,
                rows: 60,
                xpix: 1600,
                ypix: 1200,
                is_tty: true,
            },
        );
        assert!(a.kitty && a.k_scale == 6 && a.k_cols == 90 && a.k_rows == 24);
        let b = compute_layout(
            true,
            TtyInfo {
                cols: 100,
                rows: 40,
                xpix: 800,
                ypix: 640,
                is_tty: true,
            },
        );
        assert!(b.k_scale == 6 && b.k_cols == 90 && b.k_rows == 30);
        let c = compute_layout(
            false,
            TtyInfo {
                cols: 80,
                rows: 24,
                xpix: 0,
                ypix: 0,
                is_tty: true,
            },
        );
        assert!(!c.kitty && c.cols == 80 && c.rows == 24);
    }
}
