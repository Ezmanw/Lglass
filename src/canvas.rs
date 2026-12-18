//! Batched 2D drawing (SDF rounded rects, strokes, soft shadows) + anti-aliased text.
use crate::shaders::{CANVAS_FS, CANVAS_VS};
use miniquad::*;
use std::collections::HashMap;

#[repr(C)]
#[derive(Clone, Copy)]
struct V {
    pos: [f32; 2],
    loc: [f32; 2],
    col: [f32; 4],
    p0: [f32; 4],
    p1: [f32; 4],
}

#[repr(C)]
struct U {
    res: [f32; 2],
}

/// An RGBA colour, each channel 0..1.
pub type Color = [f32; 4];

/// Colour from a `0xRRGGBB` hex value (opaque).
pub fn rgba(hex: u32) -> Color {
    [((hex >> 16) & 255) as f32 / 255.0, ((hex >> 8) & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0, 1.0]
}
/// Multiply a colour's alpha by `a`.
pub fn alpha(c: Color, a: f32) -> Color {
    [c[0], c[1], c[2], c[3] * a]
}
/// Linear blend of two colours.
pub fn lerp_c(a: Color, b: Color, t: f32) -> Color {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, a[3] + (b[3] - a[3]) * t]
}

/// Horizontal text alignment about the anchor x.
#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    /// Anchor is the left edge.
    Left,
    /// Anchor is the centre.
    Center,
    /// Anchor is the right edge.
    Right,
}

#[derive(Clone, Copy)]
struct Glyph {
    uv: [f32; 4],
    w: f32,
    h: f32,
    xmin: f32,
    ymin: f32,
    adv: f32,
}

const ATLAS: u32 = 1024;
const MAX_QUADS: usize = 6000;

/// Batched 2D drawing (SDF shapes, lines, text) into the current render pass.
pub struct Canvas {
    pipe: Pipeline,
    vb: BufferId,
    ib: BufferId,
    atlas: TextureId,
    verts: Vec<V>,
    fonts: Vec<fontdue::Font>,
    cache: HashMap<(usize, char, u32), Glyph>,
    shelf: (u32, u32, u32),
    res: [f32; 2],
    clip: Option<[i32; 4]>,
}

impl Canvas {
    /// Create the canvas with the given TTF/OTF font files (a `font` argument elsewhere is an index into this list).
    pub fn new(ctx: &mut dyn RenderingBackend, fonts: &[&[u8]]) -> Self {
        let shader = ctx
            .new_shader(
                ShaderSource::Glsl { vertex: CANVAS_VS, fragment: CANVAS_FS },
                ShaderMeta {
                    uniforms: UniformBlockLayout { uniforms: vec![UniformDesc::new("u_res", UniformType::Float2)] },
                    images: vec!["u_atlas".into()],
                },
            )
            .unwrap_or_else(|e| panic!("canvas shader: {e:?}"));
        let pipe = ctx.new_pipeline(
            &[BufferLayout::default()],
            &[
                VertexAttribute::new("a_pos", VertexFormat::Float2),
                VertexAttribute::new("a_loc", VertexFormat::Float2),
                VertexAttribute::new("a_col", VertexFormat::Float4),
                VertexAttribute::new("a_p0", VertexFormat::Float4),
                VertexAttribute::new("a_p1", VertexFormat::Float4),
            ],
            shader,
            PipelineParams {
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::Value(BlendValue::SourceAlpha),
                    BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                )),
                ..Default::default()
            },
        );
        let vb = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Stream, BufferSource::empty::<V>(MAX_QUADS * 4));
        let mut idx = Vec::with_capacity(MAX_QUADS * 6);
        for q in 0..MAX_QUADS as u16 {
            let b = q * 4;
            idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        }
        let ib = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(&idx));
        let atlas = ctx.new_texture(
            TextureAccess::Static,
            TextureSource::Bytes(&vec![0u8; (ATLAS * ATLAS * 4) as usize]),
            TextureParams { width: ATLAS, height: ATLAS, format: TextureFormat::RGBA8, ..Default::default() },
        );
        let fonts = fonts
            .iter()
            .map(|b| fontdue::Font::from_bytes(*b, fontdue::FontSettings::default()).expect("font"))
            .collect();
        Self { pipe, vb, ib, atlas, verts: Vec::new(), fonts, cache: HashMap::new(), shelf: (1, 1, 0), res: [1.0, 1.0], clip: None }
    }

    /// Start a batch for a `w` x `h` target and discard anything queued before.
    pub fn begin(&mut self, w: f32, h: f32) {
        self.res = [w, h];
        self.verts.clear();
    }

    fn quad(&mut self, ctx: &mut dyn RenderingBackend, x0: f32, y0: f32, x1: f32, y1: f32, loc: [[f32; 2]; 4], col: Color, p0: [f32; 4], p1: [f32; 4]) {
        if self.verts.len() / 4 >= MAX_QUADS - 1 {
            self.flush(ctx);
        }
        let p = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        for i in 0..4 {
            self.verts.push(V { pos: p[i], loc: loc[i], col, p0, p1 });
        }
    }

    /// Filled rounded rectangle, centred at (cx, cy).
    pub fn rrect(&mut self, ctx: &mut dyn RenderingBackend, cx: f32, cy: f32, w: f32, h: f32, r: f32, col: Color) {
        let (hw, hh) = (w * 0.5, h * 0.5);
        let m = 1.5;
        let loc = [[-hw - m, -hh - m], [hw + m, -hh - m], [hw + m, hh + m], [-hw - m, hh + m]];
        self.quad(ctx, cx - hw - m, cy - hh - m, cx + hw + m, cy + hh + m, loc, col, [hw, hh, r.min(hw.min(hh)), 0.0], [0.0; 4]);
    }
    /// Filled circle.
    pub fn circle(&mut self, ctx: &mut dyn RenderingBackend, cx: f32, cy: f32, r: f32, col: Color) {
        self.rrect(ctx, cx, cy, r * 2.0, r * 2.0, r, col);
    }
    /// Rounded-rectangle outline of thickness `thick`.
    pub fn stroke(&mut self, ctx: &mut dyn RenderingBackend, cx: f32, cy: f32, w: f32, h: f32, r: f32, thick: f32, col: Color) {
        let (hw, hh) = (w * 0.5, h * 0.5);
        let m = 2.0 + thick;
        let loc = [[-hw - m, -hh - m], [hw + m, -hh - m], [hw + m, hh + m], [-hw - m, hh + m]];
        self.quad(ctx, cx - hw - m, cy - hh - m, cx + hw + m, cy + hh + m, loc, col, [hw, hh, r.min(hw.min(hh)), 2.0], [thick, 0.0, 0.0, 0.0]);
    }
    /// Soft shadow of a rounded rect.
    pub fn shadow(&mut self, ctx: &mut dyn RenderingBackend, cx: f32, cy: f32, w: f32, h: f32, r: f32, soft: f32, col: Color) {
        let (hw, hh) = (w * 0.5, h * 0.5);
        let m = soft * 1.2 + 2.0;
        let loc = [[-hw - m, -hh - m], [hw + m, -hh - m], [hw + m, hh + m], [-hw - m, hh + m]];
        self.quad(ctx, cx - hw - m, cy - hh - m, cx + hw + m, cy + hh + m, loc, col, [hw, hh, r.min(hw.min(hh)), 3.0], [soft, 0.0, 0.0, 0.0]);
    }
    /// Round-capped line segment of thickness `t`.
    pub fn line(&mut self, ctx: &mut dyn RenderingBackend, a: [f32; 2], b: [f32; 2], t: f32, col: Color) {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt().max(0.001);
        let (ux, uy) = (dx / len, dy / len);
        let (nx, ny) = (-uy, ux);
        let hw = len * 0.5 + t * 0.5;
        let hh = t * 0.5;
        let m = 1.5;
        let c = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
        let corner = |sx: f32, sy: f32| {
            let (lx, ly) = (sx * (hw + m), sy * (hh + m));
            ([c[0] + ux * lx + nx * ly, c[1] + uy * lx + ny * ly], [lx, ly])
        };
        let cs = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
        if self.verts.len() / 4 >= MAX_QUADS - 1 {
            self.flush(ctx);
        }
        for (p, l) in cs {
            self.verts.push(V { pos: p, loc: l, col, p0: [hw, hh, hh, 0.0], p1: [0.0; 4] });
        }
    }

    fn glyph(&mut self, ctx: &mut dyn RenderingBackend, font: usize, ch: char, px: f32) -> Glyph {
        let key = (font, ch, (px * 4.0) as u32);
        if let Some(g) = self.cache.get(&key) {
            return *g;
        }
        let (m, bmp) = self.fonts[font].rasterize(ch, px);
        let (w, h) = (m.width as u32, m.height as u32);
        // shelf packing
        if self.shelf.0 + w + 1 > ATLAS {
            self.shelf = (1, self.shelf.1 + self.shelf.2 + 1, 0);
        }
        if self.shelf.1 + h + 1 > ATLAS {
            self.flush(ctx);
            self.cache.clear();
            self.shelf = (1, 1, 0);
        }
        let (x, y) = (self.shelf.0, self.shelf.1);
        if w > 0 && h > 0 {
            let mut rgba = Vec::with_capacity((w * h * 4) as usize);
            for c in &bmp {
                rgba.extend_from_slice(&[255, 255, 255, *c]);
            }
            ctx.texture_update_part(self.atlas, x as i32, y as i32, w as i32, h as i32, &rgba);
        }
        self.shelf.0 += w + 1;
        self.shelf.2 = self.shelf.2.max(h);
        let a = ATLAS as f32;
        let g = Glyph {
            uv: [x as f32 / a, y as f32 / a, (x + w) as f32 / a, (y + h) as f32 / a],
            w: w as f32,
            h: h as f32,
            xmin: m.xmin as f32,
            ymin: m.ymin as f32,
            adv: m.advance_width,
        };
        self.cache.insert(key, g);
        g
    }

    /// Width of `s` in pixels at size `px`.
    pub fn measure(&mut self, ctx: &mut dyn RenderingBackend, font: usize, px: f32, s: &str) -> f32 {
        s.chars().map(|c| self.glyph(ctx, font, c, px).adv).sum()
    }

    /// Draws text with its baseline-centre alignment at (x, y_center). Returns width.
    pub fn text(&mut self, ctx: &mut dyn RenderingBackend, font: usize, px: f32, x: f32, yc: f32, s: &str, col: Color, al: Align) -> f32 {
        let width = self.measure(ctx, font, px, s);
        let lm = self.fonts[font].horizontal_line_metrics(px).unwrap_or(fontdue::LineMetrics { ascent: px * 0.8, descent: -px * 0.2, line_gap: 0.0, new_line_size: px });
        // centre the cap height around yc
        let base = (yc + (lm.ascent + lm.descent) * 0.5 - px * 0.04).round();
        let mut pen = match al {
            Align::Left => x,
            Align::Center => x - width * 0.5,
            Align::Right => x - width,
        }
        .round();
        for ch in s.chars() {
            let g = self.glyph(ctx, font, ch, px);
            if g.w > 0.0 {
                let x0 = (pen + g.xmin).round();
                let y0 = (base - g.ymin - g.h).round();
                let (u0, v0, u1, v1) = (g.uv[0], g.uv[1], g.uv[2], g.uv[3]);
                self.quad(ctx, x0, y0, x0 + g.w, y0 + g.h, [[u0, v0], [u1, v0], [u1, v1], [u0, v1]], col, [0.0, 0.0, 0.0, 1.0], [0.0; 4]);
            }
            pen += g.adv;
        }
        width
    }

    /// Fill a polygon that is star-shaped around `center` (triangle fan). Edges are not anti-aliased,
    /// so draw it *under* whatever outlines it (e.g. thick strings) rather than relying on its own edge.
    pub fn poly(&mut self, ctx: &mut dyn RenderingBackend, pts: &[[f32; 2]], center: [f32; 2], col: Color) {
        let n = pts.len();
        if n < 3 {
            return;
        }
        for i in 0..n {
            if self.verts.len() / 4 >= MAX_QUADS - 1 {
                self.flush(ctx);
            }
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            // solid mode: a huge half-size makes the SDF fully inside, so alpha is 1 everywhere on the triangle
            let v = |pos: [f32; 2]| V { pos, loc: [0.0, 0.0], col, p0: [1.0e4, 1.0e4, 0.0, 0.0], p1: [0.0; 4] };
            self.verts.extend_from_slice(&[v(center), v(a), v(b), v(b)]);
        }
    }

    /// Draw one character scaled so its ink fills a `w` x `h` rectangle centred on (cx, cy).
    /// `max_stretch` limits how much wider than its natural proportions it may become (1.0 = never
    /// distort; ~1.3 lets round letters fill a square box). The glyph is rasterised at a quantised
    /// size so an animated `w`/`h` does not thrash the atlas.
    pub fn glyph_fit(&mut self, ctx: &mut dyn RenderingBackend, font: usize, ch: char, cx: f32, cy: f32, w: f32, h: f32, col: Color, max_stretch: f32) {
        if h < 2.0 || w < 2.0 {
            return;
        }
        let px = (((h / 0.72) / 8.0).round() * 8.0).max(16.0);
        let g = self.glyph(ctx, font, ch, px);
        if g.w <= 0.0 || g.h <= 0.0 {
            return;
        }
        let aspect = g.w / g.h;
        let tw = (aspect * h * max_stretch).min(w);
        let (x0, y0) = (cx - tw * 0.5, cy - h * 0.5);
        let (u0, v0, u1, v1) = (g.uv[0], g.uv[1], g.uv[2], g.uv[3]);
        self.quad(ctx, x0, y0, x0 + tw, y0 + h, [[u0, v0], [u1, v0], [u1, v1], [u0, v1]], col, [0.0, 0.0, 0.0, 1.0], [0.0; 4]);
    }

    /// Submit everything queued since `begin` (also happens automatically when a batch fills).
    pub fn flush(&mut self, ctx: &mut dyn RenderingBackend) {
        if self.verts.is_empty() {
            return;
        }
        let n = self.verts.len() / 4;
        ctx.buffer_update(self.vb, BufferSource::slice(&self.verts));
        ctx.apply_pipeline(&self.pipe);
        ctx.apply_bindings(&Bindings { vertex_buffers: vec![self.vb], index_buffer: self.ib, images: vec![self.atlas] });
        ctx.apply_uniforms(UniformsSource::table(&U { res: self.res }));
        ctx.draw(0, (n * 6) as i32, 1);
        self.verts.clear();
        let _ = self.clip;
    }
}
