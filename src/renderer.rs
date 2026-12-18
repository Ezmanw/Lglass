//! Multi-layer liquid-glass compositor on top of miniquad.
//!
//! Frame recipe:
//! ```ignore
//! r.begin_scene(ctx, bg);          // pass on the current target
//! r.backdrop(ctx, &params);        // wallpaper …
//! r.end_pass(ctx);
//! r.glass(ctx, &layer1, dpi);      // blur + blit + glass
//! r.overlay(ctx); /* text … */ r.end_pass(ctx);
//! r.glass(ctx, &layer2, dpi);      // glass that refracts layer 1 too
//! r.present(ctx);                  // blit to the window
//! ```
use crate::material::{Glass, Shape};
use crate::shaders::*;
use miniquad::*;

struct Rt {
    tex: TextureId,
    pass: RenderPass,
    w: u32,
    h: u32,
}

fn make_rt(ctx: &mut dyn RenderingBackend, w: u32, h: u32, linear: bool) -> Rt {
    let (w, h) = (w.max(1), h.max(1));
    let tex = ctx.new_render_texture(TextureParams {
        width: w,
        height: h,
        format: TextureFormat::RGBA8,
        wrap: TextureWrap::Clamp,
        min_filter: if linear { FilterMode::Linear } else { FilterMode::Nearest },
        mag_filter: if linear { FilterMode::Linear } else { FilterMode::Nearest },
        ..Default::default()
    });
    let pass = ctx.new_render_pass(tex, None);
    Rt { tex, pass, w, h }
}

struct Targets {
    w: u32,
    h: u32,
    scene: [Rt; 2],
    tmp: [Rt; 3],
    blur: [Rt; 3],
}

#[repr(C)]
struct BlitU {
    res: [f32; 2],
}
#[repr(C)]
struct BlurU {
    res: [f32; 2],
    step: [f32; 2],
}
#[repr(C)]
struct GlassU {
    res: [f32; 2],
    rect: [[f32; 4]; 4],
    shp: [[f32; 4]; 4],
    ctl: [[f32; 4]; 4],
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
    d: [f32; 4],
    tint: [f32; 4],
    shadow: [f32; 4],
    bw: [f32; 4],
    bcol: [f32; 4],
    touch: [f32; 4],
}
#[repr(C)]
struct BackU {
    res: [f32; 2],
    time: f32,
    c: [[f32; 4]; 4],
    base: [f32; 4],
    cfg: [f32; 4],
    par: [f32; 2],
}

/// Wallpaper description: four soft colour blobs on a base colour (+ optional grid).
#[derive(Clone, Copy, Debug)]
pub struct BackdropParams {
    pub time: f32,
    pub base: [f32; 3],
    /// rgb + strength.
    pub blobs: [[f32; 4]; 4],
    pub blob_size: f32,
    pub motion: f32,
    pub grid: f32,
    pub parallax: [f32; 2],
}

pub struct GlassRenderer {
    blit: Pipeline,
    blur: Pipeline,
    glass: Pipeline,
    back: Pipeline,
    vb: BufferId,
    ib: BufferId,
    t: Option<Targets>,
    cur: usize,
    pub size: (u32, u32),
}

fn pipe(ctx: &mut dyn RenderingBackend, fs: &str, uniforms: Vec<UniformDesc>, images: &[&str], blend: bool) -> Pipeline {
    let shader = ctx
        .new_shader(
            ShaderSource::Glsl { vertex: FULLSCREEN_VS, fragment: fs },
            ShaderMeta { uniforms: UniformBlockLayout { uniforms }, images: images.iter().map(|s| s.to_string()).collect() },
        )
        .unwrap_or_else(|e| panic!("shader error: {e:?}"));
    ctx.new_pipeline(
        &[BufferLayout::default()],
        &[VertexAttribute::new("a_pos", VertexFormat::Float2)],
        shader,
        PipelineParams {
            color_blend: if blend {
                Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::OneMinusValue(BlendValue::SourceAlpha)))
            } else {
                None
            },
            ..Default::default()
        },
    )
}

impl GlassRenderer {
    /// Create the renderer: compiles the shaders and allocates the quad buffers. Call once, after the GL context exists.
    pub fn new(ctx: &mut dyn RenderingBackend) -> Self {
        let u = |n: &str, t: UniformType| UniformDesc::new(n, t);
        let blit = pipe(ctx, BLIT_FS, vec![u("u_res", UniformType::Float2)], &["u_scene"], false);
        let blur = pipe(ctx, BLUR_FS, vec![u("u_res", UniformType::Float2), u("u_step", UniformType::Float2)], &["u_scene"], false);
        let glass = pipe(
            ctx,
            GLASS_FS,
            vec![
                u("u_res", UniformType::Float2),
                u("u_rect", UniformType::Float4).array(4),
                u("u_shp", UniformType::Float4).array(4),
                u("u_ctl", UniformType::Float4).array(4),
                u("u_a", UniformType::Float4),
                u("u_b", UniformType::Float4),
                u("u_c", UniformType::Float4),
                u("u_d", UniformType::Float4),
                u("u_tint", UniformType::Float4),
                u("u_shadow", UniformType::Float4),
                u("u_bw", UniformType::Float4),
                u("u_bcol", UniformType::Float4),
                u("u_touch", UniformType::Float4),
            ],
            &["u_scene", "u_blur1", "u_blur2", "u_blur3"],
            true,
        );
        let back = pipe(
            ctx,
            BACKDROP_FS,
            vec![
                u("u_res", UniformType::Float2),
                u("u_time", UniformType::Float1),
                u("u_c0", UniformType::Float4),
                u("u_c1", UniformType::Float4),
                u("u_c2", UniformType::Float4),
                u("u_c3", UniformType::Float4),
                u("u_base", UniformType::Float4),
                u("u_cfg", UniformType::Float4),
                u("u_par", UniformType::Float2),
            ],
            &[],
            false,
        );
        let vb = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Stream, BufferSource::empty::<[f32; 2]>(4));
        let ib = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(&[0u16, 1, 2, 0, 2, 3]));
        Self { blit, blur, glass, back, vb, ib, t: None, cur: 0, size: (0, 0) }
    }

    /// (Re)allocate render targets when the framebuffer size changes.
    pub fn resize(&mut self, ctx: &mut dyn RenderingBackend, w: u32, h: u32) {
        if let Some(t) = &self.t {
            if t.w == w && t.h == h {
                return;
            }
            let t = self.t.take().unwrap();
            for rt in t.scene.iter().chain(t.tmp.iter()).chain(t.blur.iter()) {
                ctx.delete_render_pass(rt.pass);
                ctx.delete_texture(rt.tex);
            }
        }
        let (w, h) = (w.max(8), h.max(8));
        let s = |d: u32| ((w / d).max(2), (h / d).max(2));
        let (a, b, c) = (s(2), s(4), s(8));
        self.t = Some(Targets {
            w,
            h,
            scene: [make_rt(ctx, w, h, true), make_rt(ctx, w, h, true)],
            tmp: [make_rt(ctx, a.0, a.1, true), make_rt(ctx, b.0, b.1, true), make_rt(ctx, c.0, c.1, true)],
            blur: [make_rt(ctx, a.0, a.1, true), make_rt(ctx, b.0, b.1, true), make_rt(ctx, c.0, c.1, true)],
        });
        self.size = (w, h);
        self.cur = 0;
    }

    fn quad(&self, ctx: &mut dyn RenderingBackend, x0: f32, y0: f32, x1: f32, y1: f32) -> Bindings {
        let v = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        ctx.buffer_update(self.vb, BufferSource::slice(&v));
        Bindings { vertex_buffers: vec![self.vb], index_buffer: self.ib, images: vec![] }
    }

    /// Start drawing into the current target, clearing it.
    pub fn begin_scene(&mut self, ctx: &mut dyn RenderingBackend, clear: [f32; 3]) {
        let t = self.t.as_ref().expect("resize first");
        ctx.begin_pass(Some(t.scene[self.cur].pass), PassAction::clear_color(clear[0], clear[1], clear[2], 1.0));
    }
    /// Draw more on top of the current target (e.g. text over a glass layer).
    pub fn overlay(&mut self, ctx: &mut dyn RenderingBackend) {
        let t = self.t.as_ref().expect("resize first");
        ctx.begin_pass(Some(t.scene[self.cur].pass), PassAction::Nothing);
    }
    /// End the pass started by `begin_scene` or `overlay`.
    pub fn end_pass(&mut self, ctx: &mut dyn RenderingBackend) {
        ctx.end_render_pass();
    }

    /// Draw the animated blob wallpaper (optional; any content can sit behind the glass).
    pub fn backdrop(&mut self, ctx: &mut dyn RenderingBackend, p: &BackdropParams) {
        let (w, h) = self.size;
        let b = self.quad(ctx, 0.0, 0.0, w as f32, h as f32);
        ctx.apply_pipeline(&self.back);
        ctx.apply_bindings(&b);
        let u = BackU {
            res: [w as f32, h as f32],
            time: p.time,
            c: p.blobs,
            base: [p.base[0], p.base[1], p.base[2], 1.0],
            cfg: [p.blob_size, p.motion, p.grid, 0.0],
            par: p.parallax,
        };
        ctx.apply_uniforms(UniformsSource::table(&u));
        ctx.draw(0, 6, 1);
    }

    fn fs_pass(&self, ctx: &mut dyn RenderingBackend, pipe: &Pipeline, src: TextureId, dst: (u32, u32), step: Option<[f32; 2]>) {
        let b = self.quad(ctx, 0.0, 0.0, dst.0 as f32, dst.1 as f32);
        ctx.apply_pipeline(pipe);
        let mut b = b;
        b.images = vec![src];
        ctx.apply_bindings(&b);
        match step {
            Some(s) => ctx.apply_uniforms(UniformsSource::table(&BlurU { res: [dst.0 as f32, dst.1 as f32], step: s })),
            None => ctx.apply_uniforms(UniformsSource::table(&BlitU { res: [dst.0 as f32, dst.1 as f32] })),
        }
        ctx.draw(0, 6, 1);
    }

    /// Build the 3-level blur pyramid from the current target.
    fn blur_chain(&self, ctx: &mut dyn RenderingBackend) {
        let t = self.t.as_ref().unwrap();
        let mut src = t.scene[self.cur].tex;
        let mut src_size = (t.w, t.h);
        for lvl in 0..3 {
            let tmp = &t.tmp[lvl];
            let out = &t.blur[lvl];
            let sz = (tmp.w, tmp.h);
            // horizontal
            ctx.begin_pass(Some(tmp.pass), PassAction::Nothing);
            self.fs_pass(ctx, &self.blur, src, sz, Some([1.0 / src_size.0 as f32 * if lvl == 0 { 2.0 } else { 1.0 }, 0.0]));
            ctx.end_render_pass();
            // vertical
            ctx.begin_pass(Some(out.pass), PassAction::Nothing);
            self.fs_pass(ctx, &self.blur, tmp.tex, sz, Some([0.0, 1.0 / sz.1 as f32]));
            ctx.end_render_pass();
            src = out.tex;
            src_size = sz;
        }
    }

    /// Composite one layer of glass over the current target. Afterwards the result is current.
    pub fn glass(&mut self, ctx: &mut dyn RenderingBackend, items: &[Glass], dpi: f32) {
        if items.is_empty() {
            return;
        }
        self.blur_chain(ctx);
        let (w, h) = self.size;
        let next = 1 - self.cur;
        let t = self.t.as_ref().unwrap();
        let (src, dst) = (&t.scene[self.cur], &t.scene[next]);
        ctx.begin_pass(Some(dst.pass), PassAction::Nothing);
        self.fs_pass(ctx, &self.blit, src.tex, (w, h), None);

        ctx.apply_pipeline(&self.glass);
        for g in items {
            if g.shapes.is_empty() {
                continue;
            }
            let m = &g.material;
            let mut u = GlassU {
                res: [w as f32, h as f32],
                rect: [[0.0; 4]; 4],
                shp: [[0.0; 4]; 4],
                ctl: [[0.0; 4]; 4],
                a: [g.shapes.len().min(4) as f32, m.merge * dpi, m.bezel, dpi],
                b: [m.ior, m.magnify, m.blur, m.dispersion],
                c: [m.refraction, m.specular, m.light_angle, g.press],
                d: [m.saturation, m.brightness, m.noise, m.fresnel],
                tint: m.tint,
                shadow: [m.shadow[0], m.shadow[1], m.shadow[2], g.opacity],
                bw: [m.border_w, m.border_dir, 0.0, 0.0],
                bcol: m.border,
                touch: g.touch,
            };
            let mut bb = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            let mut min_bezel = f32::MAX;
            for (i, s) in g.shapes.iter().take(4).enumerate() {
                let b = s.bounds();
                bb = [bb[0].min(b[0]), bb[1].min(b[1]), bb[2].max(b[2]), bb[3].max(b[3])];
                match *s {
                    Shape::Rect { c, half, radius, exp } => {
                        u.rect[i] = [c[0], c[1], half[0], half[1]];
                        u.shp[i] = [radius, exp, 0.0, 0.0];
                        min_bezel = min_bezel.min(half[0].min(half[1]));
                    }
                    Shape::Tube { a, b: bp, ctl, radius } => {
                        u.rect[i] = [a[0], a[1], bp[0], bp[1]];
                        u.shp[i] = [radius, 2.0, 1.0, 0.0];
                        u.ctl[i] = [ctl[0], ctl[1], 0.0, 0.0];
                        min_bezel = min_bezel.min(radius);
                    }
                }
            }
            // Default bezel: as wide as the thinnest feature allows (capped) — scaled to dpi in shader.
            if m.bezel <= 0.0 {
                u.a[2] = (min_bezel / dpi * 0.62).clamp(2.0, 30.0);
            } else {
                u.a[2] = m.bezel.min(min_bezel / dpi);
            }
            let pad = (m.shadow[1].abs() + m.shadow[2] + 6.0) * dpi * if m.shadow[0] > 0.0 { 1.0 } else { 0.0 } + 6.0 * dpi + m.merge * dpi;
            let grow = 1.0 + g.press * 0.3;
            let (cx, cy) = ((bb[0] + bb[2]) * 0.5, (bb[1] + bb[3]) * 0.5);
            let (hw, hh) = ((bb[2] - bb[0]) * 0.5 * grow + pad, (bb[3] - bb[1]) * 0.5 * grow + pad);
            let mut bind = self.quad(ctx, (cx - hw).floor(), (cy - hh).floor(), (cx + hw).ceil(), (cy + hh).ceil());
            let tt = self.t.as_ref().unwrap();
            bind.images = vec![src.tex, tt.blur[0].tex, tt.blur[1].tex, tt.blur[2].tex];
            ctx.apply_bindings(&bind);
            ctx.apply_uniforms(UniformsSource::table(&u));
            ctx.draw(0, 6, 1);
        }
        ctx.end_render_pass();
        self.cur = next;
    }

    /// Blit the finished frame to the window (call inside the default pass, last).
    pub fn present(&mut self, ctx: &mut dyn RenderingBackend) {
        let t = self.t.as_ref().unwrap();
        let (w, h) = (t.w, t.h);
        ctx.begin_default_pass(PassAction::Nothing);
        self.fs_pass(ctx, &self.blit, t.scene[self.cur].tex, (w, h), None);
        ctx.end_render_pass();
        ctx.commit_frame();
    }

    /// Read back the current frame as top-down RGBA8 (for screenshots).
    pub fn read_pixels(&self, ctx: &mut dyn RenderingBackend) -> (u32, u32, Vec<u8>) {
        let t = self.t.as_ref().unwrap();
        let (w, h) = (t.w, t.h);
        let mut buf = vec![0u8; (w * h * 4) as usize];
        ctx.texture_read_pixels(t.scene[self.cur].tex, &mut buf);
        // GL render targets are stored bottom-up.
        let row = (w * 4) as usize;
        let mut out = vec![0u8; buf.len()];
        for y in 0..h as usize {
            let src = (h as usize - 1 - y) * row;
            out[y * row..(y + 1) * row].copy_from_slice(&buf[src..src + row]);
        }
        for px in out.chunks_mut(4) {
            px[3] = 255;
        }
        (w, h, out)
    }
}
