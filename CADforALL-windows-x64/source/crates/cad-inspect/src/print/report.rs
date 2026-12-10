//! All print checks for one solid, plus per-triangle overlay colours.

use super::features::{small_features, SmallFeature};
use super::overhang::{overhang_map, OverhangClass, OverhangMap};
use super::palette::{self, Rgb};
use super::summary::{summary, PrintSummary};
use super::thickness::{thickness_map, ThicknessMap};
use super::PrintSettings;
use cad_kernel::Solid;
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize)]
pub struct BodyReport {
    pub summary: PrintSummary,
    pub overhang: OverhangMap,
    pub thickness: ThicknessMap,
    pub small_features: Vec<SmallFeature>,
    /// Face indices (`Solid::faces`) with overhanging triangles.
    pub overhang_faces: Vec<usize>,
    /// Face indices with walls thinner than the minimum.
    pub thin_faces: Vec<usize>,
}

impl BodyReport {
    /// Warnings in plain words (empty = looks printable).
    pub fn warnings(&self, s: &PrintSettings) -> Vec<String> {
        let mut w = Vec::new();
        if !self.summary.watertight {
            w.push(format!("not watertight ({} open edges)", self.summary.open_edges));
        }
        if !self.summary.fits_bed {
            let z = self.summary.size;
            w.push(format!("does not fit the {}×{}×{} mm build volume ({:.1}×{:.1}×{:.1} mm)", s.bed[0], s.bed[1], s.bed[2], z[0], z[1], z[2]));
        }
        if self.overhang.support_area > 1e-6 {
            w.push(format!("needs support under {:.0} mm² of overhang", self.overhang.support_area));
        }
        if self.thickness.thin_area > 1e-6 {
            w.push(format!("walls thinner than {} mm over {:.0} mm² (thinnest {:.2} mm)", s.min_wall, self.thickness.thin_area, self.thickness.min_thickness.unwrap_or(0.0)));
        }
        for f in &self.small_features {
            w.push(format!("{:?} Ø{:.2} mm is below the minimum", f.kind, f.diameter).to_lowercase());
        }
        w
    }
}

pub fn analyze(solid: &Solid, s: &PrintSettings) -> BodyReport {
    let m = &solid.mesh;
    let overhang = overhang_map(m, s.up(), s.overhang_angle_deg);
    let thickness = thickness_map(m, s.min_wall);
    let mut of = BTreeSet::new();
    let mut tf = BTreeSet::new();
    for i in 0..m.triangles.len() {
        if matches!(overhang.class[i], OverhangClass::Overhang | OverhangClass::Flat) {
            of.insert(m.face_ids[i] as usize);
        }
        if thickness.per_tri[i] < s.min_wall {
            tf.insert(m.face_ids[i] as usize);
        }
    }
    BodyReport {
        summary: summary(m, s),
        small_features: small_features(solid, s.min_hole, s.min_pin),
        overhang,
        thickness,
        overhang_faces: of.into_iter().collect(),
        thin_faces: tf.into_iter().collect(),
    }
}

/// Which overlay to colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayKind {
    Overhang,
    Thickness,
}

/// Per-triangle colours of an overlay (`None` = body colour).
pub fn overlay_colors(solid: &Solid, r: &BodyReport, kind: OverlayKind, s: &PrintSettings) -> Vec<Option<Rgb>> {
    match kind {
        OverlayKind::Overhang => r.overhang.class.iter().map(|c| palette::overhang_color(*c)).collect(),
        OverlayKind::Thickness => {
            let small: BTreeSet<u32> = r.small_features.iter().map(|f| f.face as u32).collect();
            (0..solid.mesh.triangles.len())
                .map(|i| if small.contains(&solid.mesh.face_ids[i]) { Some(palette::SMALL) } else { palette::thickness_color(r.thickness.per_tri[i], s.min_wall) })
                .collect()
        }
    }
}
