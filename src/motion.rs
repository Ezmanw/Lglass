//! Device motion: gravity (gyro/accelerometer fusion) and shake/launch detection.
//!
//! Real sensors are fed in by the platform glue (`feed_gravity`, `feed_accel`): the web
//! build uses `DeviceMotionEvent`, mobile builds use CoreMotion / SensorManager bridges.
//! On desktops there is no sensor, so a *virtual* device is simulated from pointer/keys
//! (`virtual_tilt`, `virtual_shake`) so the interaction is still fully usable.

#[derive(Clone, Copy, Debug, Default)]
pub struct Launch {
    /// Normalised screen-space direction of the throw.
    pub dir: [f32; 2],
    /// 0..1+ strength.
    pub strength: f32,
}

#[derive(Clone, Debug)]
pub struct Motion {
    /// Smoothed gravity in screen space (x right, y down), magnitude ~1 when fully tilted.
    pub gravity: [f32; 2],
    /// Low-passed linear acceleration (g).
    pub accel: [f32; 2],
    /// True once a real sensor delivered a sample.
    pub has_sensor: bool,
    raw_g: [f32; 2],
    prev_a: [f32; 2],
    cool: f32,
    pub pending: Option<Launch>,
    virt: [f32; 2],
}

impl Default for Motion {
    fn default() -> Self {
        Self::new()
    }
}

impl Motion {
    pub fn new() -> Self {
        Self { gravity: [0.0, 0.0], accel: [0.0; 2], has_sensor: false, raw_g: [0.0; 2], prev_a: [0.0; 2], cool: 0.0, pending: None, virt: [0.0; 2] }
    }

    /// Gravity vector in device coordinates (m/s² or g; it is normalised), screen axes.
    pub fn feed_gravity(&mut self, x: f32, y: f32, z: f32) {
        let n = (x * x + y * y + z * z).sqrt().max(1e-3);
        // Device frame: x right, y up -> screen y is down, so flip y.
        self.raw_g = [-x / n, y / n];
        self.has_sensor = true;
    }

    /// Raw accelerometer (including gravity) sample, units of g. Detects shakes/flicks.
    pub fn feed_accel(&mut self, x: f32, y: f32, _z: f32) {
        self.has_sensor = true;
        let a = [x, -y];
        let jerk = [(a[0] - self.prev_a[0]), (a[1] - self.prev_a[1])];
        self.prev_a = a;
        let mag = (jerk[0] * jerk[0] + jerk[1] * jerk[1]).sqrt();
        if mag > 0.9 && self.cool <= 0.0 {
            let m = mag.max(1e-3);
            self.pending = Some(Launch { dir: [jerk[0] / m, jerk[1] / m], strength: (mag / 1.6).min(2.0) });
            self.cool = 0.45;
        }
    }

    /// Desktop fallback: tilt from pointer offset (-1..1 each axis).
    pub fn virtual_tilt(&mut self, x: f32, y: f32) {
        self.virt = [x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0)];
    }
    /// Desktop fallback: a deliberate shake / throw.
    pub fn virtual_shake(&mut self, dir: [f32; 2], strength: f32) {
        let m = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt().max(1e-3);
        self.pending = Some(Launch { dir: [dir[0] / m, dir[1] / m], strength });
    }

    pub fn update(&mut self, dt: f32) {
        self.cool -= dt;
        let src = if self.has_sensor { self.raw_g } else { self.virt };
        let k = 1.0 - (-dt * 10.0).exp();
        for i in 0..2 {
            self.gravity[i] += (src[i] - self.gravity[i]) * k;
            self.accel[i] += (self.prev_a[i] - self.accel[i]) * k;
        }
    }
    pub fn take_launch(&mut self) -> Option<Launch> {
        self.pending.take()
    }
}
