//! Axis aligned boxes.

use crate::Mesh;
use cad_core::DVec3;

/// Axis aligned box. Face ids: 0 = -X, 1 = +X, 2 = -Y, 3 = +Y, 4 = -Z, 5 = +Z.
pub fn cuboid(min: DVec3, max: DVec3) -> Mesh {
    let p = |i: usize| {
        DVec3::new(
            if i & 1 == 0 { min.x } else { max.x },
            if i & 2 == 0 { min.y } else { max.y },
            if i & 4 == 0 { min.z } else { max.z },
        )
    };
    let positions = (0..8).map(p).collect();
    // Quads listed counter-clockwise seen from outside.
    let quads: [[u32; 4]; 6] = [
        [0, 4, 6, 2], // -X
        [1, 3, 7, 5], // +X
        [0, 1, 5, 4], // -Y
        [2, 6, 7, 3], // +Y
        [0, 2, 3, 1], // -Z
        [4, 5, 7, 6], // +Z
    ];
    let mut triangles = Vec::with_capacity(12);
    let mut face_ids = Vec::with_capacity(12);
    for (f, q) in quads.iter().enumerate() {
        triangles.push([q[0], q[1], q[2]]);
        triangles.push([q[0], q[2], q[3]]);
        face_ids.extend([f as u32, f as u32]);
    }
    Mesh { positions, triangles, face_ids }
}

/// Cube of edge `size` centred at `center`.
pub fn cube(center: DVec3, size: f64) -> Mesh {
    let h = DVec3::splat(size * 0.5);
    cuboid(center - h, center + h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_box_volume_and_area() {
        let m = cuboid(DVec3::ZERO, DVec3::new(1.0, 2.0, 3.0));
        assert!((m.volume() - 6.0).abs() < 1e-12);
        assert!((m.area() - 22.0).abs() < 1e-12);
        assert!(crate::topology::is_closed(&m));
    }
}
