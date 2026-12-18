//! Side-by-side check against Apple's published Liquid Glass imagery:
//! dark striped "building" wallpaper with smoky widgets. `compare --shot out.png`
use lglass::canvas::*;
use lglass::miniquad::*;
use lglass::*;

struct App { ctx: Box<dyn RenderingBackend>, r: GlassRenderer, c: Canvas, n: u32, out: String, dark: bool }
impl EventHandler for App {
    fn update(&mut self) {}
    fn draw(&mut self) {
        let (w, h) = (900u32, 560u32);
        self.r.resize(&mut *self.ctx, w, h);
        let (wf, hf) = (w as f32, h as f32);
        self.r.begin_scene(&mut *self.ctx, [0.07, 0.08, 0.16]);
        self.c.begin(wf, hf);
        // wall + facade stripes (dark blue with an orange block), like the MacBook wallpaper
        self.c.rrect(&mut *self.ctx, wf * 0.5, hf * 0.5, wf, hf, 0.0, [0.10, 0.11, 0.24, 1.0]);
        for i in 0..70 {
            let x = i as f32 * 14.0 + 6.0;
            let orange = x > 520.0 && x < 800.0;
            let c = if orange { [0.93, 0.62, 0.16, 0.95] } else { [0.20, 0.23, 0.33, 1.0] };
            self.c.rrect(&mut *self.ctx, x, hf * 0.5, 5.0, hf, 0.0, c);
        }
        for j in 0..9 {
            self.c.rrect(&mut *self.ctx, wf * 0.5, 40.0 + j as f32 * 62.0, wf, 7.0, 0.0, [0.05, 0.06, 0.12, 0.7]);
        }
        self.c.flush(&mut *self.ctx);
        self.r.end_pass(&mut *self.ctx);
        let m = Material::liquid(self.dark);
        let s = 1.0;
        let widgets = [(150.0, 110.0, 230.0, 150.0), (150.0, 290.0, 230.0, 150.0), (400.0, 200.0, 230.0, 330.0)];
        let g: Vec<Glass> = widgets.iter().map(|&(x, y, ww, hh)| Glass::new(Shape::squircle(x, y, ww, hh, 30.0), m)).collect();
        self.r.glass(&mut *self.ctx, &g, s);
        // a pill and a round button
        let g2 = [Glass::new(Shape::pill(650.0, 470.0, 260.0, 54.0), m), Glass::new(Shape::circle(800.0, 120.0, 32.0), m)];
        self.r.glass(&mut *self.ctx, &g2, s);
        self.r.overlay(&mut *self.ctx);
        self.c.begin(wf, hf);
        let o = [1.0, 0.7, 0.2, 1.0];
        self.c.text(&mut *self.ctx, 1, 22.0, 60.0, 80.0, "San Francisco", o, Align::Left);
        self.c.text(&mut *self.ctx, 0, 54.0, 60.0, 130.0, "53°", [1.0, 1.0, 1.0, 0.95], Align::Left);
        self.c.text(&mut *self.ctx, 1, 20.0, 60.0, 270.0, "Reminders", o, Align::Left);
        self.c.text(&mut *self.ctx, 0, 17.0, 60.0, 310.0, "Install plug-ins", [1.0, 1.0, 1.0, 0.9], Align::Left);
        self.c.text(&mut *self.ctx, 1, 18.0, 650.0, 470.0, "Computer is thinking…", [1.0, 1.0, 1.0, 0.95], Align::Center);
        self.c.flush(&mut *self.ctx);
        self.r.end_pass(&mut *self.ctx);
        self.r.present(&mut *self.ctx);
        self.n += 1;
        if self.n == 4 {
            let (w, h, px) = self.r.read_pixels(&mut *self.ctx);
            #[cfg(not(target_arch = "wasm32"))]
            save_png(&self.out, w, h, &px).unwrap();
            #[cfg(target_arch = "wasm32")]
            let _ = (&self.out, w, h, &px);
            window::quit();
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let out = a.iter().position(|s| s == "--shot").and_then(|i| a.get(i + 1).cloned()).unwrap_or("compare.png".into());
    let dark = !a.iter().any(|s| s == "--light");
    start(conf::Conf { window_width: 900, window_height: 560, high_dpi: false, ..Default::default() }, move || {
        let mut ctx = window::new_rendering_backend();
        let r = GlassRenderer::new(&mut *ctx);
        let c = Canvas::new(&mut *ctx, &[include_bytes!("../assets/fonts/Inter-Regular.ttf"), include_bytes!("../assets/fonts/Inter-SemiBold.ttf")]);
        Box::new(App { ctx, r, c, n: 0, out: out.clone(), dark })
    });
}
