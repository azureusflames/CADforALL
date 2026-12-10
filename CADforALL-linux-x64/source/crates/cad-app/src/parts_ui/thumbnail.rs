//! Part preview thumbnails rendered with the CPU rasterizer of
//! `cad-automation` (no GPU / viewport needed).

use cad_automation::render::camera::ViewFrame;
use cad_automation::render::{render, Scene};
use cad_core::DVec3;
use cad_parts::{PartSpec, ThreadDisplay};

/// RGB pixels (w × h × 3) of `spec` seen from the iso direction. Threads
/// are always cosmetic here (fast).
pub fn render_part(spec: &PartSpec, w: usize, h: usize) -> Result<Vec<u8>, String> {
    let mut s = spec.clone();
    s.thread = ThreadDisplay::Cosmetic;
    let part = cad_parts::build_part(1, &s).map_err(|e| e.to_string())?;
    let solid = &part.solid;
    let view = ViewFrame::from_dir("iso", DVec3::new(1.0, -1.0, 0.8));
    let mut scene = Scene::default();
    for i in 0..solid.mesh.triangles.len() {
        scene.tris.push((solid.mesh.triangle(i), [200, 175, 120]));
    }
    for e in &solid.edges {
        scene.lines.push((e.points.clone(), [40, 40, 45], 1.0, false));
    }
    let (rgb, _) = render(&scene, &view, w, h);
    Ok(rgb)
}

#[cfg(test)]
mod tests {
    #[test]
    fn renders_pixels() {
        let spec = cad_parts::PartSpec::new(cad_parts::PartKind::HexNut);
        let px = super::render_part(&spec, 64, 48).unwrap();
        assert_eq!(px.len(), 64 * 48 * 3);
        // Something other than the background gradient was drawn.
        assert!(px.chunks(3).any(|c| c[0] < 120));
    }
}
