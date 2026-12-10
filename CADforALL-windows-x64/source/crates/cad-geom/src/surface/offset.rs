//! Offset surfaces along the natural normal.

use super::Surface;

impl Surface {
    /// Surface offset by `d` along its natural normal, if representable
    /// exactly (planes and quadrics). Returns None if the offset degenerates.
    pub fn offset(&self, d: f64) -> Option<Surface> {
        match self {
            Surface::Plane(p) => Some(Surface::Plane(p.offset(d))),
            Surface::Cylinder { axis, ref_dir, radius } => {
                let r = radius + d;
                (r > 1e-9).then_some(Surface::Cylinder { axis: *axis, ref_dir: *ref_dir, radius: r })
            }
            Surface::Cone { axis, ref_dir, radius, half_angle } => Some(Surface::Cone {
                axis: *axis,
                ref_dir: *ref_dir,
                radius: radius + d / half_angle.cos(),
                half_angle: *half_angle,
            }),
            Surface::Sphere { center, dir, ref_dir, radius } => {
                let r = radius + d;
                (r > 1e-9).then_some(Surface::Sphere { center: *center, dir: *dir, ref_dir: *ref_dir, radius: r })
            }
            Surface::Torus { center, dir, ref_dir, major, minor } => {
                let r = minor + d;
                (r > 1e-9).then_some(Surface::Torus { center: *center, dir: *dir, ref_dir: *ref_dir, major: *major, minor: r })
            }
            _ => None,
        }
    }
}
