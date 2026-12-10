//! Cosmetic threads: no geometry, drawn as dashed construction lines — the
//! thread root cylinder seen in two axial planes plus the end circles — the
//! way drawings show threads.

use super::SceneInputs;
use crate::scene::{SketchEntity, SketchGeom, SketchOverlay, SketchStyle};
use cad_core::{DVec2, DVec3};

/// Scene id namespace of cosmetic-thread overlays (not pickable as model items).
pub const COSMETIC_SKETCH: u64 = (1 << 59) | (1 << 60);

fn overlay(id: u64, origin: DVec3, x: DVec3, y: DVec3, entities: Vec<SketchGeom>) -> SketchOverlay {
    SketchOverlay {
        id,
        origin,
        x_dir: x,
        y_dir: y,
        entities: entities.into_iter().enumerate().map(|(i, geom)| SketchEntity { id: i as u64, geom, style: SketchStyle::Construction }).collect(),
        dimensions: vec![],
        visible: true,
        active: false,
        decor: Default::default(),
    }
}

pub fn threads(inp: &SceneInputs, out: &mut Vec<SketchOverlay>) {
    let state = inp.preview.unwrap_or(inp.base);
    for (n, t) in state.cosmetic_threads.iter().enumerate() {
        let dir = t.dir.normalize_or_zero();
        if dir == DVec3::ZERO {
            continue;
        }
        let e1 = dir.any_orthonormal_vector();
        let e2 = dir.cross(e1);
        let (r, len) = (t.root_radius, t.length);
        let base = COSMETIC_SKETCH | ((n as u64) << 3);
        for (k, y) in [e1, e2].into_iter().enumerate() {
            let lines = vec![
                SketchGeom::Line { a: DVec2::new(0.0, r), b: DVec2::new(len, r) },
                SketchGeom::Line { a: DVec2::new(0.0, -r), b: DVec2::new(len, -r) },
            ];
            out.push(overlay(base | k as u64, t.origin, dir, y, lines));
        }
        for (k, z) in [0.0, len].into_iter().enumerate() {
            let circle = vec![SketchGeom::Circle { center: DVec2::ZERO, radius: r }];
            out.push(overlay(base | (2 + k as u64), t.origin + dir * z, e1, e2, circle));
        }
    }
}
