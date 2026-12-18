//! Glass material description and per-platform presets.

/// One glass shape. Coordinates are framebuffer pixels, origin top-left.
#[derive(Clone, Copy, Debug)]
pub enum Shape {
    /// Rounded rectangle / squircle: centre, half-size, corner radius, corner exponent
    /// (2 = circular, ~4-5 = Apple "continuous" corners).
    Rect { c: [f32; 2], half: [f32; 2], radius: f32, exp: f32 },
    /// A quadratic-Bézier tube (rope / wire) from `a` to `b`, bending toward `ctl`.
    Tube { a: [f32; 2], b: [f32; 2], ctl: [f32; 2], radius: f32 },
}

impl Shape {
    /// A rounded rectangle (circular corners).
    pub fn rect(cx: f32, cy: f32, w: f32, h: f32, radius: f32) -> Self {
        Shape::Rect { c: [cx, cy], half: [w * 0.5, h * 0.5], radius: radius.min(w.min(h) * 0.5), exp: 2.0 }
    }
    /// A rounded rectangle with Apple-style continuous (squircle) corners.
    pub fn squircle(cx: f32, cy: f32, w: f32, h: f32, radius: f32) -> Self {
        Shape::Rect { c: [cx, cy], half: [w * 0.5, h * 0.5], radius: radius.min(w.min(h) * 0.5), exp: 4.0 }
    }
    /// A pill: the radius is half the height.
    pub fn pill(cx: f32, cy: f32, w: f32, h: f32) -> Self {
        Self::rect(cx, cy, w, h, h * 0.5)
    }
    /// A circle of radius `r`.
    pub fn circle(cx: f32, cy: f32, r: f32) -> Self {
        Self::rect(cx, cy, r * 2.0, r * 2.0, r)
    }
    /// A tube along a quadratic Bézier; `sag` displaces the middle of the curve (a hanging rope).
    pub fn tube(a: [f32; 2], b: [f32; 2], sag: [f32; 2], radius: f32) -> Self {
        let m = [(a[0] + b[0]) * 0.5 + sag[0], (a[1] + b[1]) * 0.5 + sag[1]];
        // quadratic control point so the *curve* (not the control) is displaced by `sag`
        let ctl = [2.0 * m[0] - 0.5 * (a[0] + b[0]), 2.0 * m[1] - 0.5 * (a[1] + b[1])];
        Shape::Tube { a, b, ctl, radius }
    }
    /// Bounding box (min x, min y, max x, max y).
    pub fn bounds(&self) -> [f32; 4] {
        match *self {
            Shape::Rect { c, half, .. } => [c[0] - half[0], c[1] - half[1], c[0] + half[0], c[1] + half[1]],
            Shape::Tube { a, b, ctl, radius } => {
                let xs = [a[0], b[0], ctl[0]];
                let ys = [a[1], b[1], ctl[1]];
                let mn = |v: [f32; 3]| v.iter().cloned().fold(f32::MAX, f32::min);
                let mx = |v: [f32; 3]| v.iter().cloned().fold(f32::MIN, f32::max);
                [mn(xs) - radius, mn(ys) - radius, mx(xs) + radius, mx(ys) + radius]
            }
        }
    }
}

/// Everything that makes glass look like *this* glass.
#[derive(Clone, Copy, Debug)]
pub struct Material {
    /// Width (px at dpi=1) of the curved bezel where refraction happens. 0 = use shape default.
    pub bezel: f32,
    /// Index of refraction (1.0 none, 1.5 glass).
    pub ior: f32,
    /// 0 disables refraction (frosted / flat styles), 1 = physical.
    pub refraction: f32,
    /// Inner magnification (1 = none; >1 = loupe).
    pub magnify: f32,
    /// 0..1 : sharp -> frosted (maps through 3 blur mips).
    pub blur: f32,
    /// Chromatic dispersion strength.
    pub dispersion: f32,
    /// Tint (premultiplied-ish: rgb + mix amount).
    pub tint: [f32; 4],
    pub saturation: f32,
    pub brightness: f32,
    /// Rim specular strength.
    pub specular: f32,
    /// Light direction angle in radians (screen space, 0 = from right, PI*1.25 ~ top-left).
    pub light_angle: f32,
    /// Inner fresnel glow.
    pub fresnel: f32,
    /// Film grain / acrylic noise.
    pub noise: f32,
    /// Drop shadow: strength, y offset (px), softness (px).
    pub shadow: [f32; 3],
    /// Outline width (px) and colour (rgba).
    pub border_w: f32,
    pub border: [f32; 4],
    /// 0..1 how much the border is lit directionally (liquid) vs uniform (flat).
    pub border_dir: f32,
    /// Smooth-union radius when several shapes are drawn together.
    pub merge: f32,
}

impl Default for Material {
    fn default() -> Self {
        Material::liquid(false)
    }
}

impl Material {
    /// Apple-style Liquid Glass.
    pub fn liquid(dark: bool) -> Self {
        Material {
            bezel: 0.0,
            ior: 1.5,
            refraction: 1.0,
            magnify: 1.0,
            blur: 0.38,
            dispersion: 0.0,
            tint: if dark { [0.0, 0.0, 0.0, 0.14] } else { [1.0, 1.0, 1.0, 0.26] },
            saturation: 1.05,
            brightness: 1.0,
            specular: 0.34,
            light_angle: -60.0f32.to_radians(),
            fresnel: 0.0,
            noise: 0.0,
            shadow: [if dark { 0.0 } else { 0.10 }, 4.0, 12.0],
            border_w: 0.0,
            border: [1.0, 1.0, 1.0, 0.0],
            border_dir: 1.0,
            merge: 0.0,
        }
    }
    /// Windows 11 Fluent: acrylic. Heavy blur, grain, hairline reveal border, almost no refraction.
    pub fn fluent(dark: bool) -> Self {
        Material {
            bezel: 6.0,
            ior: 1.2,
            refraction: 0.10,
            magnify: 1.0,
            blur: 0.78,
            dispersion: 0.0,
            tint: if dark { [0.13, 0.14, 0.17, 0.62] } else { [0.97, 0.98, 1.0, 0.62] },
            saturation: 1.25,
            brightness: 1.0,
            specular: 0.20,
            light_angle: std::f32::consts::PI * 1.5,
            fresnel: 0.0,
            noise: 0.035,
            shadow: [if dark { 0.45 } else { 0.18 }, 6.0, 18.0],
            border_w: 1.0,
            border: if dark { [1.0, 1.0, 1.0, 0.16] } else { [0.0, 0.0, 0.0, 0.14] },
            border_dir: 0.6,
            merge: 0.0,
        }
    }
    /// GNOME / libadwaita: flat, opaque-ish cards with soft shadows and a hairline.
    pub fn adwaita(dark: bool) -> Self {
        Material {
            bezel: 5.0,
            ior: 1.1,
            refraction: 0.0,
            magnify: 1.0,
            blur: 0.55,
            dispersion: 0.0,
            tint: if dark { [0.22, 0.22, 0.24, 0.90] } else { [1.0, 1.0, 1.0, 0.90] },
            saturation: 1.0,
            brightness: 1.0,
            specular: 0.0,
            light_angle: std::f32::consts::PI * 1.5,
            fresnel: 0.0,
            noise: 0.0,
            shadow: [if dark { 0.5 } else { 0.16 }, 2.0, 10.0],
            border_w: 1.0,
            border: if dark { [1.0, 1.0, 1.0, 0.10] } else { [0.0, 0.0, 0.0, 0.14] },
            border_dir: 0.0,
            merge: 0.0,
        }
    }
    /// Material You (M3): tonal surface, large radii, elevation shadow, a whisper of glass.
    pub fn material3(dark: bool) -> Self {
        Material {
            bezel: 10.0,
            ior: 1.3,
            refraction: 0.22,
            magnify: 1.0,
            blur: 0.60,
            dispersion: 0.0,
            tint: if dark { [0.20, 0.17, 0.26, 0.82] } else { [0.97, 0.93, 1.0, 0.84] },
            saturation: 1.15,
            brightness: 1.0,
            specular: 0.18,
            light_angle: std::f32::consts::PI * 1.5,
            fresnel: 0.10,
            noise: 0.0,
            shadow: [if dark { 0.55 } else { 0.22 }, 4.0, 14.0],
            border_w: 0.0,
            border: [1.0, 1.0, 1.0, 0.0],
            border_dir: 0.0,
            merge: 0.0,
        }
    }
    /// Replace the tint colour and strength.
    pub fn with_tint(mut self, rgb: [f32; 3], a: f32) -> Self {
        self.tint = [rgb[0], rgb[1], rgb[2], a];
        self
    }
    /// Set the blur level, 0 (sharp) to 1 (heavily frosted).
    pub fn with_blur(mut self, b: f32) -> Self {
        self.blur = b;
        self
    }
    /// Set the loupe magnification (1 = none).
    pub fn with_magnify(mut self, m: f32) -> Self {
        self.magnify = m;
        self
    }
    /// Remove the drop shadow.
    pub fn no_shadow(mut self) -> Self {
        self.shadow[0] = 0.0;
        self
    }
}

/// A drawable piece of glass: up to four shapes merged with a smooth union.
#[derive(Clone, Debug)]
pub struct Glass {
    pub shapes: Vec<Shape>,
    pub material: Material,
    /// 0..1 interaction energy (brightens, deepens refraction).
    pub press: f32,
    /// Pointer glow (x, y, radius px, strength).
    pub touch: [f32; 4],
    /// Overall opacity 0..1 (fade in/out).
    pub opacity: f32,
}

impl Glass {
    /// One piece of glass built from a single shape.
    pub fn new(shape: Shape, material: Material) -> Self {
        Self { shapes: vec![shape], material, press: 0.0, touch: [0.0; 4], opacity: 1.0 }
    }
    /// Several shapes (at most four) merged with a smooth union.
    pub fn merged(shapes: &[Shape], material: Material) -> Self {
        Self { shapes: shapes.iter().take(4).cloned().collect(), material, press: 0.0, touch: [0.0; 4], opacity: 1.0 }
    }
    /// Set the overall opacity, 0..1 (for fades).
    pub fn opacity(mut self, o: f32) -> Self {
        self.opacity = o.clamp(0.0, 1.0);
        self
    }
    /// Set the interaction energy, 0..1: brightens the glass and deepens the refraction.
    pub fn press(mut self, p: f32) -> Self {
        self.press = p;
        self
    }
    /// Set the pointer glow: position, radius in px, strength.
    pub fn touch(mut self, x: f32, y: f32, r: f32, s: f32) -> Self {
        self.touch = [x, y, r, s];
        self
    }
}

/// The design language a platform uses by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Platform {
    /// macOS / iOS / iPadOS / visionOS: Liquid Glass.
    Apple,
    /// Windows 11: Fluent Design.
    Fluent,
    /// Linux (GTK / libadwaita).
    Gnome,
    /// Android: Material 3 / Material You.
    Material3,
}

impl Platform {
    /// Every platform design language.
    pub const ALL: [Platform; 4] = [Platform::Apple, Platform::Fluent, Platform::Gnome, Platform::Material3];

    /// The native look of the platform we are compiled for / running on.
    pub fn detect() -> Platform {
        if cfg!(any(target_os = "macos", target_os = "ios")) {
            Platform::Apple
        } else if cfg!(target_os = "windows") {
            Platform::Fluent
        } else if cfg!(target_os = "android") {
            Platform::Material3
        } else if cfg!(target_arch = "wasm32") {
            // Web builds pick from navigator.userAgent via `Platform::from_user_agent`.
            Platform::Apple
        } else {
            Platform::Gnome
        }
    }

    /// Pick the design language from a browser User-Agent string (used by the web build).
    pub fn from_user_agent(ua: &str) -> Platform {
        let u = ua.to_ascii_lowercase();
        if u.contains("android") {
            Platform::Material3
        } else if u.contains("iphone") || u.contains("ipad") || u.contains("mac os") || u.contains("macintosh") {
            Platform::Apple
        } else if u.contains("windows") {
            Platform::Fluent
        } else {
            Platform::Gnome
        }
    }

    /// Human-readable name of the design language.
    pub fn name(&self) -> &'static str {
        match self {
            Platform::Apple => "Liquid Glass",
            Platform::Fluent => "Fluent",
            Platform::Gnome => "GTK Adwaita",
            Platform::Material3 => "Material 3",
        }
    }

    /// The glass material for this design language.
    pub fn material(&self, dark: bool) -> Material {
        match self {
            Platform::Apple => Material::liquid(dark),
            Platform::Fluent => Material::fluent(dark),
            Platform::Gnome => Material::adwaita(dark),
            Platform::Material3 => Material::material3(dark),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tube_bounds_contain_the_whole_curve() {
        let t = Shape::tube([0.0, 0.0], [100.0, 0.0], [0.0, 30.0], 5.0);
        let b = t.bounds();
        assert!(b[0] <= -5.0 && b[2] >= 105.0);
        // the curve sags 30px, so the box must reach at least that far down
        assert!(b[3] >= 30.0, "{b:?}");
    }

    #[test]
    fn rect_helpers_clamp_the_radius() {
        if let Shape::Rect { radius, .. } = Shape::rect(0.0, 0.0, 40.0, 10.0, 999.0) {
            assert_eq!(radius, 5.0);
        } else {
            panic!("expected a rect");
        }
        assert!(matches!(Shape::pill(0.0, 0.0, 40.0, 10.0), Shape::Rect { radius, .. } if radius == 5.0));
    }

    #[test]
    fn user_agents_map_to_platforms() {
        assert_eq!(Platform::from_user_agent("Mozilla/5.0 (Linux; Android 14; Pixel 8)"), Platform::Material3);
        assert_eq!(Platform::from_user_agent("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)"), Platform::Apple);
        assert_eq!(Platform::from_user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)"), Platform::Fluent);
        assert_eq!(Platform::from_user_agent("Mozilla/5.0 (X11; Linux x86_64)"), Platform::Gnome);
    }

    #[test]
    fn materials_are_physically_sane() {
        for p in Platform::ALL {
            for dark in [false, true] {
                let m = p.material(dark);
                assert!(m.ior >= 1.0 && m.ior < 2.5);
                assert!((0.0..=1.0).contains(&m.blur));
                assert!(m.tint.iter().all(|c| (0.0..=1.0).contains(c)));
                assert!(m.refraction >= 0.0 && m.saturation > 0.0);
            }
        }
        // only Liquid Glass actually refracts at full strength
        assert!(Platform::Apple.material(true).refraction > Platform::Gnome.material(true).refraction);
    }

    #[test]
    fn glass_builders_cap_merged_shapes_at_four() {
        let shapes: Vec<Shape> = (0..9).map(|i| Shape::circle(i as f32 * 10.0, 0.0, 4.0)).collect();
        let g = Glass::merged(&shapes, Material::default()).opacity(2.0);
        assert_eq!(g.shapes.len(), 4);
        assert_eq!(g.opacity, 1.0);
    }
}
