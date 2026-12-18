//! Lglass showcase. `cargo run --example demo` (add `-- --shot out.png [platform]` for a headless capture).
use lglass::canvas::*;
use lglass::miniquad::*;
use lglass::spring::*;
use lglass::*;

struct Demo {
    ctx: Box<dyn RenderingBackend>,
    r: GlassRenderer,
    c: Canvas,
    t: f32,
    last: f64,
    mouse: (f32, f32),
    down: bool,
    thumb: Interactive,
    plat: Platform,
    frames: u32,
    shot: Option<String>,
}

impl Demo {
    fn new(plat: Platform, shot: Option<String>) -> Self {
        let mut ctx = window::new_rendering_backend();
        let r = GlassRenderer::new(&mut *ctx);
        let c = Canvas::new(&mut *ctx, &[include_bytes!("../assets/fonts/Inter-Regular.ttf"), include_bytes!("../assets/fonts/Inter-SemiBold.ttf")]);
        Self { ctx, r, c, t: 0.0, last: date::now(), mouse: (400.0, 300.0), down: false, thumb: Interactive::new(), plat, frames: 0, shot }
    }
}

impl EventHandler for Demo {
    fn update(&mut self) {}
    fn mouse_motion_event(&mut self, x: f32, y: f32) {
        self.mouse = (x, y);
    }
    fn mouse_button_down_event(&mut self, _: MouseButton, x: f32, y: f32) {
        self.down = true;
        self.mouse = (x, y);
    }
    fn mouse_button_up_event(&mut self, _: MouseButton, _: f32, _: f32) {
        self.down = false;
    }
    fn draw(&mut self) {
        let now = date::now();
        let dt = ((now - self.last) as f32).clamp(0.0, 0.05);
        self.last = now;
        self.t += dt.max(0.016);
        let dpi = window::dpi_scale();
        let (sw, sh) = window::screen_size();
        let (w, h) = ((sw) as u32, (sh) as u32);
        self.r.resize(&mut *self.ctx, w, h);
        let dark = true;
        let m = self.plat.material(dark);
        let (wf, hf) = (w as f32, h as f32);
        let m_ = (self.mouse.0, self.mouse.1);
        let bd = BackdropParams {
            time: self.t,
            base: [0.03, 0.035, 0.045],
            blobs: [[0.0; 4]; 4],
            blob_size: 0.42,
            motion: 1.0,
            grid: 0.0,
            parallax: [0.0, 0.0],
        };
        self.r.begin_scene(&mut *self.ctx, [0.0; 3]);
        self.r.backdrop(&mut *self.ctx, &bd);
        self.c.begin(wf, hf);
        // sharp, high-contrast content for the glass to bend
        let words = ["Photos", "Music", "Maps", "Weather", "Wallet", "Safari", "Notes", "Clock"];
        for row in 0..9 {
            let y = hf * (0.06 + 0.105 * row as f32);
            self.c.rrect(&mut *self.ctx, wf * 0.5, y + 22.0 * dpi, wf * 0.9, 3.0 * dpi, 1.5, [1.0, 1.0, 1.0, 0.35]);
            for i in 0..7 {
                let x = wf * (0.1 + 0.13 * i as f32);
                let col = [[1.0, 0.85, 0.2, 1.0], [0.4, 0.9, 1.0, 1.0], [1.0, 1.0, 1.0, 1.0]][(row + i) % 3];
                self.c.text(&mut *self.ctx, 1, 20.0 * dpi, x, y, words[(row * 3 + i) % 8], col, Align::Center);
            }
        }
        self.c.text(&mut *self.ctx, 1, 64.0 * dpi, wf * 0.5, hf * 0.14, "Lglass", [1.0, 1.0, 1.0, 1.0], Align::Center);
        self.c.flush(&mut *self.ctx);
        self.r.end_pass(&mut *self.ctx);

        // layer 1: panel + capsules
        let s = dpi;
        let panel = Glass::new(Shape::squircle(wf * 0.5, hf * 0.62, 560.0 * s, 250.0 * s, 44.0 * s), m);
        let pill = Glass::new(Shape::pill(wf * 0.5 - 150.0 * s, hf * 0.62 - 60.0 * s, 200.0 * s, 56.0 * s), m);
        // spring-y lens that follows the pointer
        self.thumb.update(dt, (m_.0, m_.1), m_, true, self.down);
        let (c, jw, jh) = self.thumb.jelly(0.35);
        let lens = Glass::new(Shape::pill(c.0, c.1, 150.0 * s * jw, 92.0 * s * jh), m.with_magnify(1.35).with_blur(0.0)).press(self.thumb.press.x);
        // rope sagging with virtual gravity
        let rope = Glass::new(Shape::tube([wf * 0.5 + 40.0 * s, hf * 0.62 + 60.0 * s], [wf * 0.5 + 230.0 * s, hf * 0.62 + 60.0 * s], [0.0, 22.0 * s * (self.t * 2.0).sin() + 22.0 * s], 11.0 * s), m);
        self.r.glass(&mut *self.ctx, &[panel], dpi);
        self.r.glass(&mut *self.ctx, &[pill, rope], dpi);
        self.r.glass(&mut *self.ctx, &[lens], dpi);
        self.r.overlay(&mut *self.ctx);
        self.c.begin(wf, hf);
        self.c.text(&mut *self.ctx, 1, 22.0 * s, wf * 0.5 - 150.0 * s, hf * 0.62 - 60.0 * s, self.plat.name(), [1.0; 4], Align::Center);
        self.c.flush(&mut *self.ctx);
        self.r.end_pass(&mut *self.ctx);
        self.r.present(&mut *self.ctx);
        self.frames += 1;
        if self.frames == 6 {
            if let Some(p) = self.shot.clone() {
                let (w, h, px) = self.r.read_pixels(&mut *self.ctx);
                #[cfg(not(target_arch = "wasm32"))]
                save_png(&p, w, h, &px).unwrap();
                #[cfg(target_arch = "wasm32")]
                let _ = (&p, w, h, &px);
                window::quit();
            }
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let shot = a.iter().position(|s| s == "--shot").and_then(|i| a.get(i + 1).cloned());
    let plat = match a.iter().position(|s| s == "--shot").and_then(|i| a.get(i + 2)).map(|s| s.as_str()) {
        Some("fluent") => Platform::Fluent,
        Some("gnome") => Platform::Gnome,
        Some("m3") => Platform::Material3,
        Some("apple") => Platform::Apple,
        _ => Platform::detect(),
    };
    let conf = conf::Conf { window_title: "Lglass".into(), window_width: 1000, window_height: 640, high_dpi: true, sample_count: 1, ..Default::default() };
    start(conf, move || Box::new(Demo::new(plat, shot.clone())));
}
