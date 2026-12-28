//! Volume, centroid and inertia tensor of a closed mesh (divergence theorem,
//! Eberly "Polyhedral Mass Properties").

use crate::Mesh;
use cad_core::{BBox3, DMat3, DVec3};

/// Mass properties of a closed, outward-oriented mesh with uniform density.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MassProperties {
    pub volume: f64,
    pub mass: f64,
    pub area: f64,
    pub centroid: DVec3,
    /// Inertia tensor about the centroid (mass-weighted), world axes.
    pub inertia: DMat3,
    pub bbox: BBox3,
}

/// Computes [`MassProperties`] with the given density (mass = density * volume).
pub fn mass_properties(mesh: &Mesh, density: f64) -> MassProperties {
    let bbox = mesh.bbox();
    if mesh.triangles.is_empty() || mesh.positions.is_empty() {
        return MassProperties {
            volume: 0.0,
            mass: 0.0,
            area: 0.0,
            centroid: DVec3::ZERO,
            inertia: DMat3::ZERO,
            bbox,
        };
    }
    // Shift origin to the bbox center to avoid O(offset^2) cancellation in volume/inertia.
    let origin = if bbox.is_empty() { DVec3::ZERO } else { bbox.center() };
    // Integrals of 1, x, y, z, x², y², z², xy, yz, zx in shifted coordinates.
    let mut intg = [0.0f64; 10];
    for i in 0..mesh.triangles.len() {
        let [q0, q1, q2] = mesh.triangle(i);
        let (p0, p1, p2) = (q0 - origin, q1 - origin, q2 - origin);
        let d = (p1 - p0).cross(p2 - p0);
        let sub = |w0: f64, w1: f64, w2: f64| {
            let t0 = w0 + w1;
            let f1 = t0 + w2;
            let t1 = w0 * w0;
            let t2 = t1 + w1 * t0;
            let f2 = t2 + w2 * f1;
            let f3 = w0 * t1 + w1 * t2 + w2 * f2;
            let g0 = f2 + w0 * (f1 + w0);
            let g1 = f2 + w1 * (f1 + w1);
            let g2 = f2 + w2 * (f1 + w2);
            (f1, f2, f3, g0, g1, g2)
        };
        let (f1x, f2x, f3x, g0x, g1x, g2x) = sub(p0.x, p1.x, p2.x);
        let (_f1y, f2y, f3y, g0y, g1y, g2y) = sub(p0.y, p1.y, p2.y);
        let (_f1z, f2z, f3z, g0z, g1z, g2z) = sub(p0.z, p1.z, p2.z);
        intg[0] += d.x * f1x;
        intg[1] += d.x * f2x;
        intg[2] += d.y * f2y;
        intg[3] += d.z * f2z;
        intg[4] += d.x * f3x;
        intg[5] += d.y * f3y;
        intg[6] += d.z * f3z;
        intg[7] += d.x * (p0.y * g0x + p1.y * g1x + p2.y * g2x);
        intg[8] += d.y * (p0.z * g0y + p1.z * g1y + p2.z * g2y);
        intg[9] += d.z * (p0.x * g0z + p1.x * g1z + p2.x * g2z);
    }
    let mult = [1.0 / 6.0, 1.0 / 24.0, 1.0 / 24.0, 1.0 / 24.0, 1.0 / 60.0, 1.0 / 60.0, 1.0 / 60.0, 1.0 / 120.0, 1.0 / 120.0, 1.0 / 120.0];
    for (v, m) in intg.iter_mut().zip(mult) {
        *v *= m;
    }
    let volume = intg[0];
    let mass = volume * density;
    let c = if volume.abs() > 1e-30 { DVec3::new(intg[1], intg[2], intg[3]) / volume } else { DVec3::ZERO };
    let centroid = origin + c;
    let inertia = if volume.abs() > 1e-30 {
        let xx = density * (intg[5] + intg[6]) - mass * (c.y * c.y + c.z * c.z);
        let yy = density * (intg[4] + intg[6]) - mass * (c.z * c.z + c.x * c.x);
        let zz = density * (intg[4] + intg[5]) - mass * (c.x * c.x + c.y * c.y);
        let xy = -(density * intg[7] - mass * c.x * c.y);
        let yz = -(density * intg[8] - mass * c.y * c.z);
        let xz = -(density * intg[9] - mass * c.z * c.x);
        DMat3::from_cols(DVec3::new(xx, xy, xz), DVec3::new(xy, yy, yz), DVec3::new(xz, yz, zz))
    } else {
        DMat3::ZERO
    };
    MassProperties { volume, mass, area: mesh.area(), centroid, inertia, bbox }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::cuboid;

    #[test]
    fn box_inertia() {
        let (a, b, c) = (1.0, 2.0, 3.0);
        let m = cuboid(DVec3::new(5.0, -1.0, 2.0), DVec3::new(5.0 + a, -1.0 + b, 2.0 + c));
        let p = mass_properties(&m, 2.0);
        assert!((p.volume - 6.0).abs() < 1e-9);
        assert!((p.mass - 12.0).abs() < 1e-9);
        assert!((p.centroid - DVec3::new(5.5, 0.0, 3.5)).length() < 1e-9);
        let ix = p.mass / 12.0 * (b * b + c * c);
        let iy = p.mass / 12.0 * (a * a + c * c);
        let iz = p.mass / 12.0 * (a * a + b * b);
        assert!((p.inertia.x_axis.x - ix).abs() < 1e-8, "{:?}", p.inertia);
        assert!((p.inertia.y_axis.y - iy).abs() < 1e-8);
        assert!((p.inertia.z_axis.z - iz).abs() < 1e-8);
        assert!(p.inertia.x_axis.y.abs() < 1e-8 && p.inertia.y_axis.z.abs() < 1e-8 && p.inertia.x_axis.z.abs() < 1e-8);
    }
}
