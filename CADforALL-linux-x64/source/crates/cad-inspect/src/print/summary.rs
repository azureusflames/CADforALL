//! Print summary: volume, filament use, bounding box vs bed, mesh health.

use super::frame::build_axes;
use super::PrintSettings;
use cad_mesh::Mesh;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct PrintSummary {
    /// mm³
    pub volume: f64,
    /// mm²
    pub area: f64,
    /// Solid (100 % infill) filament length, metres.
    pub filament_m: f64,
    /// Solid filament mass, grams.
    pub filament_g: f64,
    /// Size along bed x, bed y and the build direction, mm.
    pub size: [f64; 3],
    pub fits_bed: bool,
    pub watertight: bool,
    pub manifold: bool,
    pub open_edges: usize,
    /// Separate shells (pieces) in the mesh.
    pub shells: usize,
}

pub fn summary(mesh: &Mesh, s: &PrintSettings) -> PrintSummary {
    let volume = mesh.volume().abs();
    let r = s.filament_diameter * 0.5;
    let (x, y, z) = build_axes(s.up());
    let size = [x, y, z].map(|a| {
        let (l, h) = mesh.positions.iter().fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p.dot(a)), h.max(p.dot(a))));
        (h - l).max(0.0)
    });
    let open = cad_mesh::topology::boundary_edges(mesh).len();
    PrintSummary {
        volume,
        area: mesh.area(),
        filament_m: volume / (std::f64::consts::PI * r * r) / 1000.0,
        filament_g: volume / 1000.0 * s.density,
        size,
        fits_bed: super::orient::fits_bed(mesh, s.up(), s.bed, s.bed_margin),
        watertight: open == 0,
        manifold: cad_mesh::topology::is_manifold(mesh),
        open_edges: open,
        shells: cad_mesh::topology::connected_components(mesh).len(),
    }
}
