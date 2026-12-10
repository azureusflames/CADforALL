//! DXF 2D import/export.
//!
//! Read: ASCII DXF R12 … R2018 — LINE, CIRCLE, ARC, ELLIPSE, LWPOLYLINE,
//! POLYLINE/VERTEX (bulges → arcs), SPLINE, POINT, TEXT/MTEXT; layers (with
//! colour and linetype), ACI and true colours, mirrored OCS (extrusion −Z).
//! Block definitions and INSERTs are skipped.
//!
//! Write: R12 (AC1009) ASCII for maximum compatibility — LINE/CIRCLE/ARC
//! natively, ellipses and splines as 2D POLYLINEs; LTYPE table with
//! CONTINUOUS, HIDDEN, CENTER, PHANTOM, DASHED; LAYER table.

mod bulge;
mod codes;
mod color;
mod entities;
mod read;
mod write;
#[cfg(test)]
mod tests;

pub use bulge::bulge_to_arc;
pub use color::{aci_to_rgb, rgb_to_aci};
pub use read::read;
pub use write::{write, write_document, write_polylines, DrawingPolyline};

use crate::Result;
use cad_core::DVec2;
use cad_geom::Curve2;
use std::path::Path;

/// Geometry carried by an entity.
#[derive(Clone, Debug, PartialEq)]
pub enum DxfGeometry {
    Curve(Curve2),
    Point(DVec2),
    /// Annotation text (`rotation` in radians).
    Text { pos: DVec2, height: f64, rotation: f64, text: String },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DxfColor {
    #[default]
    ByLayer,
    /// AutoCAD colour index 1..=255.
    Aci(u8),
    Rgb([u8; 3]),
}

impl DxfColor {
    pub fn rgb(self, layer_color: u8) -> [u8; 3] {
        match self {
            DxfColor::ByLayer => aci_to_rgb(layer_color),
            DxfColor::Aci(i) => aci_to_rgb(i),
            DxfColor::Rgb(c) => c,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum LineType {
    #[default]
    ByLayer,
    Continuous,
    Hidden,
    Center,
    Phantom,
    Dashed,
    Other(String),
}

impl LineType {
    pub fn dxf_name(&self) -> &str {
        match self {
            LineType::ByLayer => "BYLAYER",
            LineType::Continuous => "CONTINUOUS",
            LineType::Hidden => "HIDDEN",
            LineType::Center => "CENTER",
            LineType::Phantom => "PHANTOM",
            LineType::Dashed => "DASHED",
            LineType::Other(s) => s,
        }
    }
    pub fn from_dxf(s: &str) -> LineType {
        match s.to_ascii_uppercase().as_str() {
            "BYLAYER" | "" => LineType::ByLayer,
            "CONTINUOUS" => LineType::Continuous,
            n if n.starts_with("HIDDEN") => LineType::Hidden,
            n if n.starts_with("CENTER") => LineType::Center,
            n if n.starts_with("PHANTOM") => LineType::Phantom,
            n if n.starts_with("DASHED") => LineType::Dashed,
            _ => LineType::Other(s.to_string()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DxfEntity {
    pub geometry: DxfGeometry,
    pub layer: String,
    pub color: DxfColor,
    pub linetype: LineType,
}

impl DxfEntity {
    pub fn curve(c: Curve2) -> Self {
        DxfEntity { geometry: DxfGeometry::Curve(c), layer: "0".into(), color: DxfColor::ByLayer, linetype: LineType::ByLayer }
    }
    pub fn on_layer(mut self, layer: &str) -> Self {
        self.layer = layer.into();
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DxfLayer {
    pub name: String,
    /// ACI colour (1..=255).
    pub color: u8,
    pub linetype: LineType,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DxfDocument {
    pub entities: Vec<DxfEntity>,
    pub layers: Vec<DxfLayer>,
    /// `$INSUNITS` when present (values are not rescaled).
    pub units: Option<cad_core::LengthUnit>,
}

pub fn read_file(path: &Path) -> Result<DxfDocument> {
    read(&String::from_utf8_lossy(&std::fs::read(path)?))
}

pub fn write_file(path: &Path, entities: &[DxfEntity]) -> Result<()> {
    std::fs::write(path, write(entities))?;
    Ok(())
}
