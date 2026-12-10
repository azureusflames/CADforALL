//! Results → coloured overlay triangles + legend.

use super::job::Results;
use crate::scene::analysis::AnalysisOverlay;
use cad_inspect::print::palette::{self, Rgb};
use cad_inspect::print::report::{overlay_colors, OverlayKind};
use egui::Color32;

fn c(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

pub fn build(r: &Results, kind: OverlayKind, key: u64) -> AnalysisOverlay {
    let s = &r.settings;
    let mut tris = Vec::new();
    for b in &r.bodies {
        for (i, col) in overlay_colors(&b.solid, &b.report, kind, s).into_iter().enumerate() {
            if let Some(col) = col {
                tris.push((b.solid.mesh.triangle(i), c(col)));
            }
        }
    }
    let (title, legend, notes) = match kind {
        OverlayKind::Overhang => {
            let area: f64 = r.bodies.iter().map(|b| b.report.overhang.support_area).sum();
            let d = s.up();
            ("Overhangs".to_string(), palette::overhang_legend(s.overhang_angle_deg), vec![format!("Support footprint {area:.0} mm²"), format!("Build direction ({:.2}, {:.2}, {:.2})", d.x, d.y, d.z)])
        }
        OverlayKind::Thickness => {
            let thin: f64 = r.bodies.iter().map(|b| b.report.thickness.thin_area).sum();
            let min = r.bodies.iter().filter_map(|b| b.report.thickness.min_thickness).fold(f64::INFINITY, f64::min);
            let mut notes = vec![format!("Thin area {thin:.0} mm²")];
            if min.is_finite() {
                notes.push(format!("Thinnest wall {min:.2} mm"));
            }
            ("Wall thickness".to_string(), palette::thickness_legend(s.min_wall), notes)
        }
    };
    AnalysisOverlay { key, title, tris, legend: legend.into_iter().map(|(rgb, l)| (c(rgb), l)).collect(), notes }
}
