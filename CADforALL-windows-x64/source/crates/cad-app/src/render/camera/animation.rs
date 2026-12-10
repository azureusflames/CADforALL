//! Smooth camera transitions (standard views, zoom fit).

use super::Camera;

#[derive(Clone, Copy, Debug)]
pub struct CameraAnimation {
    pub from: Camera,
    pub to: Camera,
    pub start: f64,
    pub duration: f64,
}

fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl CameraAnimation {
    pub fn new(from: Camera, to: Camera, now: f64, duration: f64) -> Self {
        Self { from, to, start: now, duration: duration.max(0.0) }
    }

    /// Camera at time `now`; second value is true when finished.
    pub fn sample(&self, now: f64) -> (Camera, bool) {
        if self.duration <= 1e-6 {
            return (self.to, true);
        }
        let raw = (now - self.start) / self.duration;
        let t = ease(raw);
        let mut c = self.to;
        c.rot = self.from.rot.slerp(self.to.rot, t).normalize();
        c.target = self.from.target.lerp(self.to.target, t);
        let (d0, d1) = (self.from.distance.max(1e-6).ln(), self.to.distance.max(1e-6).ln());
        c.distance = (d0 + (d1 - d0) * t).exp();
        (c, raw >= 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::camera::StandardView;

    #[test]
    fn endpoints() {
        let a = Camera::default();
        let b = Camera { rot: StandardView::Top.rotation(), distance: 10.0, ..a };
        let anim = CameraAnimation::new(a, b, 0.0, 1.0);
        let (s, done) = anim.sample(0.0);
        assert!(!done && (s.distance - a.distance).abs() < 1e-9);
        let (e, done) = anim.sample(1.0);
        assert!(done && (e.distance - 10.0).abs() < 1e-9);
    }
}
