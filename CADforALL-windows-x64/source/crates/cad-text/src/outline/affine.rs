//! 2D affine maps (Bézier control points transform exactly).

use cad_core::DVec2;

/// `p ↦ M p + t` with `M = [cx cy]` (columns).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine2 {
    pub cx: DVec2,
    pub cy: DVec2,
    pub t: DVec2,
}

impl Affine2 {
    pub const IDENTITY: Affine2 = Affine2 { cx: DVec2::X, cy: DVec2::Y, t: DVec2::ZERO };

    pub fn apply(&self, p: DVec2) -> DVec2 {
        self.cx * p.x + self.cy * p.y + self.t
    }

    /// `self ∘ other` (apply `other` first).
    pub fn then_after(&self, other: &Affine2) -> Affine2 {
        Affine2 { cx: self.cx * other.cx.x + self.cy * other.cx.y, cy: self.cx * other.cy.x + self.cy * other.cy.y, t: self.apply(other.t) }
    }

    pub fn translation(t: DVec2) -> Affine2 {
        Affine2 { t, ..Self::IDENTITY }
    }

    /// Uniform scale `s` with a horizontal shear `shear` (x += shear * y): font units → mm.
    pub fn scale_shear(s: f64, shear: f64) -> Affine2 {
        Affine2 { cx: DVec2::new(s, 0.0), cy: DVec2::new(s * shear, s), t: DVec2::ZERO }
    }

    pub fn rotation(angle: f64) -> Affine2 {
        let (sn, cs) = angle.sin_cos();
        Affine2 { cx: DVec2::new(cs, sn), cy: DVec2::new(-sn, cs), t: DVec2::ZERO }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compose_order() {
        let r = Affine2::rotation(std::f64::consts::FRAC_PI_2);
        let t = Affine2::translation(DVec2::new(1.0, 0.0));
        // translate first, then rotate: (0,0) -> (1,0) -> (0,1)
        let p = r.then_after(&t).apply(DVec2::ZERO);
        assert!((p - DVec2::new(0.0, 1.0)).length() < 1e-12);
    }
}
