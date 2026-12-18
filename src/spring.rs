//! Damped-spring animation primitives, parameterised the way Apple's
//! `Spring(response:dampingFraction:)` is: `response` is the (undamped) period in
//! seconds, `damping` is the damping ratio (1 = critical, <1 = overshoots).

/// Spring tuning in Apple's terms: `response` is the period in seconds, `damping` the damping ratio (1 = critical).
#[derive(Clone, Copy, Debug)]
pub struct SpringCfg {
    pub response: f32,
    pub damping: f32,
}

impl SpringCfg {
    /// Build a configuration from a response time and damping ratio.
    pub const fn new(response: f32, damping: f32) -> Self {
        Self { response, damping }
    }
    /// Quick, slightly bouncy: buttons, toggles.
    pub const SNAPPY: Self = Self::new(0.28, 0.72);
    /// The "liquid" bounce used when a glass element is pressed / released.
    pub const LIQUID: Self = Self::new(0.34, 0.52);
    /// Very bouncy; pieces popping into place.
    pub const BOUNCY: Self = Self::new(0.45, 0.38);
    /// No overshoot; layout & fades.
    pub const SMOOTH: Self = Self::new(0.42, 1.0);
    /// Follows a pointer tightly.
    pub const TRACK: Self = Self::new(0.12, 0.9);
    /// Slow, floppy rope / jelly.
    pub const ROPE: Self = Self::new(0.55, 0.16);
}

/// A single damped spring chasing `target`.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
    pub target: f32,
    pub cfg: SpringCfg,
}

impl Spring {
    /// A spring at rest at `x`.
    pub fn new(x: f32, cfg: SpringCfg) -> Self {
        Self { x, v: 0.0, target: x, cfg }
    }
    /// Jump to `x` instantly, with no velocity.
    pub fn snap(&mut self, x: f32) {
        self.x = x;
        self.target = x;
        self.v = 0.0;
    }
    /// Set the value the spring moves toward.
    pub fn set(&mut self, t: f32) {
        self.target = t;
    }
    /// Kick the spring with an instantaneous velocity.
    pub fn impulse(&mut self, dv: f32) {
        self.v += dv;
    }
    /// Advance by `dt` seconds. Sub-steps internally, so large time steps stay stable.
    pub fn step(&mut self, dt: f32) {
        let w = std::f32::consts::TAU / self.cfg.response.max(1e-3);
        let k = w * w;
        let c = 2.0 * self.cfg.damping * w;
        // Sub-stepped semi-implicit Euler: unconditionally well-behaved for UI dts.
        let n = ((dt / (1.0 / 240.0)).ceil() as i32).clamp(1, 60);
        let h = dt / n as f32;
        for _ in 0..n {
            let a = k * (self.target - self.x) - c * self.v;
            self.v += a * h;
            self.x += self.v * h;
        }
    }
    /// True when the spring has effectively stopped on its target.
    pub fn settled(&self) -> bool {
        (self.x - self.target).abs() < 1e-3 && self.v.abs() < 1e-2
    }
}

/// Two springs, one per axis.
#[derive(Clone, Copy, Debug)]
pub struct Spring2 {
    pub x: Spring,
    pub y: Spring,
}

impl Spring2 {
    /// Both axes at rest at (`x`, `y`).
    pub fn new(x: f32, y: f32, cfg: SpringCfg) -> Self {
        Self { x: Spring::new(x, cfg), y: Spring::new(y, cfg) }
    }
    /// Set both targets.
    pub fn set(&mut self, x: f32, y: f32) {
        self.x.set(x);
        self.y.set(y);
    }
    /// Jump both axes instantly.
    pub fn snap(&mut self, x: f32, y: f32) {
        self.x.snap(x);
        self.y.snap(y);
    }
    /// Advance both axes.
    pub fn step(&mut self, dt: f32) {
        self.x.step(dt);
        self.y.step(dt);
    }
    /// Current position.
    pub fn pos(&self) -> (f32, f32) {
        (self.x.x, self.y.x)
    }
    /// Current velocity.
    pub fn vel(&self) -> (f32, f32) {
        (self.x.v, self.y.v)
    }
}

/// Spring-driven rectangle (cx, cy, w, h).
#[derive(Clone, Copy, Debug)]
pub struct SpringRect {
    /// A spring-driven rectangle: centre and size.
    pub c: Spring2,
    pub s: Spring2,
}
impl SpringRect {
    /// Start at `r` = [cx, cy, w, h].
    pub fn new(r: [f32; 4], cfg: SpringCfg) -> Self {
        Self { c: Spring2::new(r[0], r[1], cfg), s: Spring2::new(r[2], r[3], cfg) }
    }
    /// Set the target rectangle.
    pub fn set(&mut self, r: [f32; 4]) {
        self.c.set(r[0], r[1]);
        self.s.set(r[2], r[3]);
    }
    /// Change the spring tuning of all four components (for example to disable bounce).
    pub fn set_cfg(&mut self, cfg: SpringCfg) {
        self.c.x.cfg = cfg;
        self.c.y.cfg = cfg;
        self.s.x.cfg = cfg;
        self.s.y.cfg = cfg;
    }
    /// Jump to `r` instantly.
    pub fn snap(&mut self, r: [f32; 4]) {
        self.c.snap(r[0], r[1]);
        self.s.snap(r[2], r[3]);
    }
    /// Advance all four components.
    pub fn step(&mut self, dt: f32) {
        self.c.step(dt);
        self.s.step(dt);
    }
    /// Current rectangle [cx, cy, w, h].
    pub fn get(&self) -> [f32; 4] {
        [self.c.x.x, self.c.y.x, self.s.x.x, self.s.y.x]
    }
}

/// The interaction model behind every glass control: press-grow, hover lift,
/// velocity squash-and-stretch ("jelly") and a pointer-following touch glow.
#[derive(Clone, Copy, Debug)]
pub struct Interactive {
    pub press: Spring,
    pub hover: Spring,
    pub pos: Spring2,
    pub glow: Spring2,
    pub stretch: Spring2,
    last: (f32, f32),
    primed: bool,
}

impl Default for Interactive {
    fn default() -> Self {
        Self::new()
    }
}

impl Interactive {
    pub fn new() -> Self {
        Self {
            press: Spring::new(0.0, SpringCfg::LIQUID),
            hover: Spring::new(0.0, SpringCfg::SMOOTH),
            pos: Spring2::new(0.0, 0.0, SpringCfg::LIQUID),
            glow: Spring2::new(0.0, 0.0, SpringCfg::TRACK),
            stretch: Spring2::new(0.0, 0.0, SpringCfg::new(0.3, 0.38)),
            last: (0.0, 0.0),
            primed: false,
        }
    }
    /// `anchor` = where the control wants to be (centre). `pointer` = pointer position.
    pub fn update(&mut self, dt: f32, anchor: (f32, f32), pointer: (f32, f32), hovered: bool, pressed: bool) {
        if !self.primed {
            self.pos.snap(anchor.0, anchor.1);
            self.glow.snap(pointer.0, pointer.1);
            self.last = anchor;
            self.primed = true;
        }
        self.press.set(if pressed { 1.0 } else { 0.0 });
        self.hover.set(if hovered || pressed { 1.0 } else { 0.0 });
        self.pos.set(anchor.0, anchor.1);
        if pressed || hovered {
            self.glow.set(pointer.0, pointer.1);
        }
        self.press.step(dt);
        self.hover.step(dt);
        self.pos.step(dt);
        self.glow.step(dt);
        // Velocity-driven stretch target.
        let (vx, vy) = self.pos.vel();
        let k = 0.00035;
        self.stretch.set((vx * k).clamp(-0.35, 0.35), (vy * k).clamp(-0.35, 0.35));
        self.stretch.step(dt);
        self.last = anchor;
    }
    /// Returns (centre, width scale, height scale) with area-preserving jelly deformation.
    pub fn jelly(&self, grow: f32) -> ((f32, f32), f32, f32) {
        let g = 1.0 + self.press.x * grow;
        let (sx, sy) = (self.pos.vel().0.abs() * 0.0004, self.pos.vel().1.abs() * 0.0004);
        let sx = sx.min(0.4);
        let sy = sy.min(0.4);
        let w = g * (1.0 + sx - sy * 0.6);
        let h = g * (1.0 + sy - sx * 0.6);
        (self.pos.pos(), w, h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(mut s: Spring, secs: f32) -> (Spring, f32) {
        let mut peak: f32 = s.x;
        for _ in 0..(secs * 240.0) as i32 {
            s.step(1.0 / 240.0);
            peak = peak.max(s.x);
        }
        (s, peak)
    }

    #[test]
    fn critically_damped_never_overshoots() {
        let mut s = Spring::new(0.0, SpringCfg::SMOOTH);
        s.set(1.0);
        let (s, peak) = run(s, 3.0);
        assert!(peak <= 1.001, "overshot to {peak}");
        assert!(s.settled());
    }

    #[test]
    fn underdamped_overshoots_then_settles() {
        let mut s = Spring::new(0.0, SpringCfg::BOUNCY);
        s.set(1.0);
        let (s, peak) = run(s, 4.0);
        assert!(peak > 1.15, "expected a bounce, peak {peak}");
        assert!(s.settled());
    }

    #[test]
    fn stable_for_huge_timesteps() {
        let mut s = Spring::new(0.0, SpringCfg::ROPE);
        s.set(1.0);
        for _ in 0..200 {
            s.step(0.5); // a stalled frame must not explode the simulation
        }
        assert!(s.x.is_finite() && s.x.abs() < 5.0);
    }

    #[test]
    fn impulse_and_snap() {
        let mut s = Spring::new(2.0, SpringCfg::SNAPPY);
        s.impulse(10.0);
        s.step(0.05);
        assert!(s.x > 2.0);
        s.snap(7.0);
        assert!(s.settled() && s.x == 7.0);
    }

    #[test]
    fn spring_rect_follows_target() {
        let mut r = SpringRect::new([0.0, 0.0, 10.0, 10.0], SpringCfg::SMOOTH);
        r.set([100.0, 50.0, 40.0, 20.0]);
        for _ in 0..600 {
            r.step(1.0 / 120.0);
        }
        let g = r.get();
        assert!((g[0] - 100.0).abs() < 0.1 && (g[3] - 20.0).abs() < 0.1);
    }

    #[test]
    fn interactive_grows_on_press_and_returns() {
        let mut it = Interactive::new();
        for _ in 0..120 {
            it.update(1.0 / 60.0, (50.0, 50.0), (50.0, 50.0), true, true);
        }
        assert!(it.press.x > 0.9);
        let (_, w, h) = it.jelly(0.2);
        assert!(w > 1.15 && h > 1.15);
        for _ in 0..240 {
            it.update(1.0 / 60.0, (50.0, 50.0), (50.0, 50.0), false, false);
        }
        assert!(it.press.x.abs() < 0.02);
    }
}
