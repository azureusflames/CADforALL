//! Mirror, transformed copies and pattern instancing.

use crate::solid::{FaceDef, Solid};
use cad_core::{Axis, DMat3, DMat4, DVec3, FaceTag, Plane, Role};

/// Tag of instance `instance` of a face: `Role::Copy`, same feature,
/// `index` = hash of the original tag, `sub` = instance.
pub fn copy_tag(t: FaceTag, instance: u32) -> FaceTag {
    FaceTag::new(t.feature, Role::Copy, t.hash64(), instance)
}

/// Transformed copy whose faces get [`copy_tag`]s.
pub fn transform_copy(s: &Solid, m: &DMat4, instance: u32) -> Solid {
    let defs: Vec<FaceDef> =
        s.faces.iter().map(|f| FaceDef { tag: copy_tag(f.tag, instance), surface: f.surface.transformed(m) }).collect();
    let mut out = Solid::from_parts(defs, s.mesh.transformed(m)).unwrap_or_default();
    out.exact = s.exact;
    out
}

/// Reflection matrix about a plane.
pub fn mirror_matrix(plane: &Plane) -> DMat4 {
    let n = plane.normal.normalize();
    let r = DMat3::IDENTITY - DMat3::from_cols(n * n.x, n * n.y, n * n.z) * 2.0;
    DMat4::from_translation(plane.origin) * DMat4::from_mat3(r) * DMat4::from_translation(-plane.origin)
}

/// Mirror image (copy tags with `sub = instance`).
pub fn mirror(s: &Solid, plane: &Plane, instance: u32) -> Solid {
    transform_copy(s, &mirror_matrix(plane), instance)
}

/// Original followed by `count - 1` copies spaced `spacing` along `dir`.
pub fn linear_pattern(s: &Solid, dir: DVec3, spacing: f64, count: u32) -> Vec<Solid> {
    let d = dir.normalize_or_zero() * spacing;
    let mut out = vec![s.clone()];
    for i in 1..count {
        out.push(transform_copy(s, &DMat4::from_translation(d * i as f64), i));
    }
    out
}

/// Original followed by `count - 1` rotated copies about `axis`. A
/// `total_angle` of 2pi (or more) spaces instances evenly around the axis.
pub fn circular_pattern(s: &Solid, axis: &Axis, count: u32, total_angle: f64) -> Vec<Solid> {
    let ax = Axis::new(axis.origin, axis.dir);
    let step = if total_angle >= std::f64::consts::TAU - 1e-9 || count < 2 {
        std::f64::consts::TAU / count.max(1) as f64
    } else {
        total_angle / (count - 1) as f64
    };
    let mut out = vec![s.clone()];
    for i in 1..count {
        out.push(transform_copy(s, &ax.rotation(step * i as f64), i));
    }
    out
}
