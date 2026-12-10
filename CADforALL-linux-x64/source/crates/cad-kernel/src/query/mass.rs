//! Mass properties from the tessellation (divergence theorem).

use crate::solid::Solid;
use cad_core::{DMat3, DVec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MassProps {
    pub volume: f64,
    pub area: f64,
    pub mass: f64,
    pub centroid: DVec3,
    /// Inertia tensor about the centroid, in mass * mm^2.
    pub inertia: DMat3,
}

fn outer(a: DVec3, b: DVec3) -> DMat3 {
    DMat3::from_cols(a * b.x, a * b.y, a * b.z)
}

pub fn mass_properties(s: &Solid, density: f64) -> MassProps {
    let m = &s.mesh;
    let (mut vol, mut first, mut second) = (0.0, DVec3::ZERO, DMat3::ZERO);
    for i in 0..m.triangles.len() {
        let [a, b, c] = m.triangle(i);
        let det = a.dot(b.cross(c));
        vol += det / 6.0;
        first += (a + b + c) * (det / 24.0);
        let sum = a + b + c;
        let cov = outer(a, a) + outer(b, b) + outer(c, c) + outer(sum, sum);
        second += cov * (det / 120.0);
    }
    let centroid = if vol.abs() > 1e-300 { first / vol } else { DVec3::ZERO };
    let cov_c = second - outer(centroid, centroid) * vol;
    let tr = cov_c.x_axis.x + cov_c.y_axis.y + cov_c.z_axis.z;
    let inertia = (DMat3::IDENTITY * tr - cov_c) * density;
    MassProps { volume: vol, area: m.area(), mass: vol * density, centroid, inertia }
}
