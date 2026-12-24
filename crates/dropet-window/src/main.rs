//! Native always-on-top desktop widget for dropet, built on winit + softbuffer (pure Rust).
//!
//! It shares the exact simulation/runtime and 120x80 renderer of the terminal app. The
//! window is sized as `120*S x 80*S` logical points (default S = 4 -> 480x320) and uploaded
//! as a nearest-neighbor integer-scaled framebuffer; the drop's eyes follow the pointer.

use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dropet_cli::app::{app_status, load_pet_live, now_unix, pet_save_file, sleeping_at};
use dropet_cli::config::{load_config, save_path_for, AppConfig, USAGE, VERSION};
use dropet_core::demo::demo_view_blood;
use dropet_core::fx::*;
use dropet_core::pet::*;
use dropet_core::rt::*;
use dropet_render::art::{button_hit, render_frame};
use dropet_render::canvas::{can_new, Canvas, H, W};

use softbuffer::{Context, Surface};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

const LETTERBOX: u32 = 0x0b0710;

const WINDOW_HELP: &str = "
WINDOW MODE (dropet-window):
  --scale S         logical pixel size: window is 120*S x 80*S points (default 4 -> 480x320)
  --borderless      borderless always-on-top overlay at the top-left, no titlebar
  Click the pet or the bar buttons: FEED / PLAY / POKE / WASH. During PLAY, click the
  scene (or press Space/P, or the PLAY button) while the orb glows in the upper arc.
  Keys: F feed, P play/swing, Space poke/swing, C wash, N new egg when dried, Q/Esc quit;
  right-click also quits. The drop's eyes follow your pointer.
  The window is always-on-top where the display server supports it (X11/XWayland and most
  Wayland compositors). Software-rendered with softbuffer; no GPU stack is required.";

struct App {
    cfg: AppConfig,
    rt: Runtime,
    anim: f64,
    save_path: String,
    need_save: bool,
    last_save: Instant,
    last_sleep_check: Instant,
    last_frame: Instant,
    next_frame: Instant,
    frame_dur: Duration,
    canvas: Canvas,
    window: Option<Arc<Window>>,
    context: Option<Context<Arc<Window>>>,
    surface: Option<Surface<Arc<Window>, Arc<Window>>>,
    cursor: Option<PhysicalPosition<f64>>,
    last_click: Option<(Instant, f64, f64)>,
    frames: u64,
    render_count: u64,
    exit_after_frames: Option<u64>,
}

impl App {
    fn new(cfg: AppConfig) -> Self {
        let now0 = now_unix();
        let save_path = save_path_for(&cfg);
        let rt = if cfg.demo {
            rt_new(pet_new(now0, 1))
        } else {
            let (p, _had) = load_pet_live(&cfg, &save_path, now0);
            let mut rt = rt_new(p);
            let sleeping = sleeping_at(&rt.pet, now0, cfg.sleep, cfg.awake);
            rt.sleeping = sleeping;
            rt.sleeping_prev = sleeping;
            rt.fx.t = 0.0;
            rt.fx.progress = stage_progress(&rt.pet, now0);
            rt
        };
        let now = Instant::now();
        let anim = if cfg.has_at { cfg.at } else { 0.0 };
        let frame_dur = Duration::from_nanos(1_000_000_000 / cfg.fps);
        let mut app = Self {
            cfg,
            rt,
            anim,
            save_path,
            need_save: false,
            last_save: now,
            last_sleep_check: now,
            last_frame: now,
            next_frame: now,
            frame_dur,
            canvas: can_new(),
            window: None,
            context: None,
            surface: None,
            cursor: None,
            last_click: None,
            frames: 0,
            render_count: 0,
            exit_after_frames: std::env::var("DROPET_WINDOW_TEST_FRAMES")
                .ok()
                .and_then(|s| s.parse::<u64>().ok()),
        };
        if app.cfg.demo {
            app.rt.sleeping = false;
        }
        app
    }

    fn inner_size(&self) -> (f64, f64) {
        match &self.window {
            Some(w) => {
                let s = w.inner_size();
                (s.width as f64, s.height as f64)
            }
            None => (480.0, 320.0),
        }
    }

    /// Logical canvas coordinates for a physical pointer position, plus whether it is inside.
    fn canvas_point(&self, raw_x: f64, raw_y: f64) -> (f64, f64, bool) {
        let (vw, vh) = self.inner_size();
        let s = win_scale(vw, vh);
        let sf = s as f64;
        let off_x = (vw - W as f64 * sf) * 0.5;
        let off_y = (vh - H as f64 * sf) * 0.5;
        let cx = (raw_x - off_x) / sf;
        let cy = (raw_y - off_y) / sf;
        (
            cx,
            cy,
            cx >= 0.0 && cx < W as f64 && cy >= 0.0 && cy < H as f64,
        )
    }

    fn update_gaze(&mut self, inside: bool) {
        if self.cfg.demo {
            return;
        }
        if inside {
            if let Some(pos) = self.cursor {
                let (cx, cy, _) = self.canvas_point(pos.x, pos.y);
                if cx >= 0.0 && cx < W as f64 && (13.0..67.0).contains(&cy) {
                    let dx = ((cx - 60.0) / 30.0).clamp(-1.0, 1.0);
                    let dy = ((cy - 39.0) / 21.0).clamp(-1.0, 1.0);
                    rt_set_gaze(&mut self.rt, dx, dy, true);
                } else {
                    rt_set_gaze(&mut self.rt, 0.0, 0.0, false);
                }
            }
        } else {
            rt_set_gaze(&mut self.rt, 0.0, 0.0, false);
        }
    }

    fn request_redraw(&self) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    /// Advances the animation/runtime and renders into the logical canvas.
    fn render_current(&mut self) {
        if self.cfg.demo {
            let (p, fx, sl) = demo_view_blood(self.anim, self.cfg.blood);
            render_frame(&mut self.canvas, &p, &fx, sl);
        } else {
            let now_s = now_unix();
            let now = Instant::now();
            if now.duration_since(self.last_sleep_check) >= Duration::from_millis(500) {
                self.last_sleep_check = now;
                self.rt.sleeping = sleeping_at(&self.rt.pet, now_s, self.cfg.sleep, self.cfg.awake);
            }
            let sl = self.rt.sleeping;
            let dirty = rt_tick(&mut self.rt, now_s, self.anim, sl);
            if dirty {
                self.need_save = true;
            }
            render_frame(&mut self.canvas, &self.rt.pet, &self.rt.fx, sl);
            if self.need_save || now.duration_since(self.last_save) >= Duration::from_secs(10) {
                let _ = pet_save_file(&self.save_path, &self.rt.pet);
                self.need_save = false;
                self.last_save = now;
            }
        }
        self.render_count += 1;
    }

    /// Uploads the canvas into the window framebuffer with nearest-neighbor scaling.
    fn present(&mut self) {
        let (Some(window), Some(surface)) = (self.window.as_ref(), self.surface.as_mut()) else {
            return;
        };
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        let Some(w) = NonZeroU32::new(size.width) else {
            return;
        };
        let Some(h) = NonZeroU32::new(size.height) else {
            return;
        };
        let _ = surface.resize(w, h);
        let Ok(mut buffer) = surface.buffer_mut() else {
            return;
        };
        let width = size.width as usize;
        let height = size.height as usize;
        buffer.fill(LETTERBOX);
        let s = win_scale(size.width as f64, size.height as f64) as usize;
        let s = s.max(1);
        let img_w = W * s;
        let img_h = H * s;
        if img_w <= width && img_h <= height {
            let off_x = (width - img_w) / 2;
            let off_y = (height - img_h) / 2;
            for y in 0..img_h {
                let src_row = (y / s) * W;
                let dst_row = (off_y + y) * width + off_x;
                for x in 0..img_w {
                    buffer[dst_row + x] = self.canvas.px[src_row + x / s];
                }
            }
        }
        let _ = buffer.present();
        self.frames += 1;
    }

    fn act(&mut self, action: u8) {
        if self.cfg.demo {
            return;
        }
        let now_s = now_unix();
        let changed = rt_act(&mut self.rt, action, now_s);
        if changed {
            self.need_save = true;
        }
        self.request_redraw();
    }

    fn key_action(&mut self, event_loop: &ActiveEventLoop, key: &Key) {
        match key {
            Key::Named(NamedKey::Escape) => event_loop.exit(),
            Key::Named(NamedKey::Space) => {
                if !self.cfg.demo {
                    let act = if self.rt.play_active {
                        ACT_SWING
                    } else {
                        ACT_POKE
                    };
                    self.act(act);
                }
            }
            Key::Character(s) => {
                let lower = s.to_lowercase();
                match lower.as_str() {
                    "q" => event_loop.exit(),
                    "f" | "1" => self.act(ACT_FEED),
                    "p" | "2" => self.act(ACT_PLAY),
                    "x" | "3" => self.act(ACT_POKE),
                    "c" | "w" | "4" => self.act(ACT_CLEAN),
                    "n" if !self.cfg.demo => {
                        if self.rt.pet.dead {
                            self.act(ACT_POKE);
                        } else {
                            self.act(ACT_NEW);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn pointer_click(&mut self, event_loop: &ActiveEventLoop) {
        if self.cfg.demo {
            return;
        }
        let Some(pos) = self.cursor else { return };
        let (cx, cy, inside) = self.canvas_point(pos.x, pos.y);
        if !inside {
            return;
        }
        let now = Instant::now();
        // Double-click the top-right HUD corner (the "x" spot) quits; documented for the
        // borderless overlay where there is no titlebar close button.
        if cx >= 104.0 && cy <= 13.0 {
            if let Some((t, lx, ly)) = self.last_click {
                if now.duration_since(t) <= Duration::from_millis(350)
                    && (cx - lx).abs() < 4.0
                    && (cy - ly).abs() < 4.0
                {
                    event_loop.exit();
                    return;
                }
            }
            self.last_click = Some((now, cx, cy));
        } else {
            self.last_click = Some((now, cx, cy));
        }
        let b = button_hit(cx, cy);
        let mut act = b;
        if act == 0 && cy < 67.0 {
            act = if self.rt.play_active {
                ACT_SWING
            } else {
                ACT_POKE
            };
        }
        if act == 0 {
            return;
        }
        let now_s = now_unix();
        let changed = if self.rt.pet.dead {
            rt_act(&mut self.rt, ACT_POKE, now_s)
        } else {
            rt_act(&mut self.rt, act, now_s)
        };
        if changed {
            self.need_save = true;
        }
        self.request_redraw();
    }

    fn create_window(
        &mut self,
        event_loop: &ActiveEventLoop,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let ws0 = self.cfg.shot_scale;
        let ws = ws0.clamp(2, 8);
        let win_w = (W as u64 * ws) as f64;
        let win_h = (H as u64 * ws) as f64;
        let mut attrs = Window::default_attributes()
            .with_title("dropet")
            .with_inner_size(LogicalSize::new(win_w, win_h))
            .with_decorations(!self.cfg.borderless)
            .with_resizable(true);
        if self.cfg.borderless {
            attrs = attrs.with_position(PhysicalPosition::new(0, 0));
        }
        let window = Arc::new(event_loop.create_window(attrs)?);
        window.set_window_level(winit::window::WindowLevel::AlwaysOnTop);
        let context = Context::new(window.clone())?;
        let surface = Surface::new(&context, window.clone())?;
        window.request_redraw();
        self.window = Some(window);
        self.context = Some(context);
        self.surface = Some(surface);
        self.last_frame = Instant::now();
        self.next_frame = Instant::now();
        Ok(())
    }

    fn shutdown_save(&mut self) {
        if !self.cfg.demo {
            let _ = pet_save_file(&self.save_path, &self.rt.pet);
        }
        if self.frames > 0 {
            eprintln!(
                "dropet-window: closed after {} frames ({} renders)",
                self.frames, self.render_count
            );
        }
    }
}

/// Integer nearest-neighbor pixel scale that fits the 120x80 canvas in the viewport.
fn win_scale(vw: f64, vh: f64) -> u64 {
    if vw < W as f64 || vh < H as f64 {
        return 1;
    }
    let sx = (vw / W as f64).floor() as u64;
    let sy = (vh / H as f64).floor() as u64;
    sx.min(sy).clamp(1, 12)
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            match self.create_window(event_loop) {
                Ok(()) => {
                    self.render_current();
                    self.request_redraw();
                }
                Err(e) => {
                    eprintln!("dropet-window: could not open a native window: {e}");
                    event_loop.exit();
                }
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed && !event.repeat {
                    self.key_action(event_loop, &event.logical_key);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = Some(position);
                self.update_gaze(true);
                if !self.cfg.demo {
                    self.request_redraw();
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor = None;
                self.update_gaze(false);
                if !self.cfg.demo {
                    self.request_redraw();
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if state == ElementState::Pressed {
                    match button {
                        MouseButton::Left => self.pointer_click(event_loop),
                        MouseButton::Right => event_loop.exit(),
                        _ => {}
                    }
                }
            }
            WindowEvent::Resized(_) => {
                // Only request a redraw; softbuffer will resize on present.
                self.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                self.present();
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.next_frame {
            let dt = now
                .duration_since(self.last_frame)
                .as_secs_f64()
                .clamp(0.0, 0.12);
            self.last_frame = now;
            self.anim += dt;
            self.next_frame = now + self.frame_dur;
            self.render_current();
            self.request_redraw();
        }
        if let Some(limit) = self.exit_after_frames {
            if self.frames >= limit {
                event_loop.exit();
                return;
            }
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.shutdown_save();
    }
}

fn main() {
    let cfg = load_config();
    if !cfg.parse_error.is_empty() {
        eprintln!("dropet-window: {}", cfg.parse_error);
        eprintln!("try: dropet-window --help");
        std::process::exit(2);
    }
    if cfg.version {
        println!("{VERSION}");
        return;
    }
    if cfg.help {
        println!("{USAGE}");
        println!("{WINDOW_HELP}");
        return;
    }
    let now0 = now_unix();
    if cfg.status {
        std::process::exit(app_status(&cfg, now0) as i32);
    }
    let event_loop = match EventLoop::new() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("dropet-window: could not start the event loop: {e}");
            std::process::exit(1);
        }
    };
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App::new(cfg);
    if let Err(e) = event_loop.run_app(&mut app) {
        eprintln!("dropet-window: event loop error: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_fits_and_caps() {
        assert_eq!(win_scale(480.0, 320.0), 4);
        assert_eq!(win_scale(500.0, 400.0), 4);
        assert_eq!(win_scale(1920.0, 1080.0), 12);
        assert_eq!(win_scale(100.0, 100.0), 1);
    }

    #[test]
    fn pointer_maps_to_logical_canvas_coordinates() {
        let cfg = AppConfig {
            demo: true,
            ..AppConfig::default()
        };
        let app = App::new(cfg);
        // Default window without a surface is 480x320 -> scale 4, no letterbox.
        let (cx, cy, inside) = app.canvas_point(240.0, 160.0);
        assert!(inside);
        assert!((cx - 60.0).abs() < 1e-9 && (cy - 40.0).abs() < 1e-9);
        let (lx, ly, inside) = app.canvas_point(0.0, 0.0);
        assert!(inside && lx == 0.0 && ly == 0.0);
        let (_, _, inside) = app.canvas_point(481.0, 10.0);
        assert!(!inside);
        // Bottom bar hit mapping still works in logical pixels.
        let (bx, by, _) = app.canvas_point(17.0 * 4.0, 74.0 * 4.0);
        assert_eq!(button_hit(bx, by), ACT_FEED);
        let (px, py, _) = app.canvas_point(73.0 * 4.0, 74.0 * 4.0);
        assert_eq!(button_hit(px, py), ACT_POKE);
    }
}
