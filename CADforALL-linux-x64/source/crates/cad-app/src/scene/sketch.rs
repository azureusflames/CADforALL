//! 2D sketch overlays drawn on a plane in 3D.

use cad_core::{BBox3, DVec2, DVec3};

/// Colour role of a sketch entity (mapped to theme sketch colours).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SketchStyle {
    /// Under-constrained (default sketch colour).
    #[default]
    UnderConstrained,
    FullyConstrained,
    OverConstrained,
    Construction,
}

#[derive(Clone, Debug)]
pub enum SketchGeom {
    Point(DVec2),
    Line { a: DVec2, b: DVec2 },
    Circle { center: DVec2, radius: f64 },
    /// CCW from `start` to `end` angle (radians).
    Arc { center: DVec2, radius: f64, start: f64, end: f64 },
    Polyline(Vec<DVec2>),
}

impl SketchGeom {
    /// Discretise into 2D points (single point for `Point`).
    pub fn polyline(&self) -> Vec<DVec2> {
        match self {
            Self::Point(p) => vec![*p],
            Self::Line { a, b } => vec![*a, *b],
            Self::Circle { center, radius } => arc_points(*center, *radius, 0.0, std::f64::consts::TAU),
            Self::Arc { center, radius, start, end } => {
                let mut e = *end;
                while e <= *start {
                    e += std::f64::consts::TAU;
                }
                arc_points(*center, *radius, *start, e)
            }
            Self::Polyline(p) => p.clone(),
        }
    }
}

fn arc_points(c: DVec2, r: f64, a0: f64, a1: f64) -> Vec<DVec2> {
    let n = (((a1 - a0).abs() / std::f64::consts::TAU) * 96.0).ceil().max(8.0) as usize;
    (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f64 / n as f64;
            c + DVec2::new(a.cos(), a.sin()) * r
        })
        .collect()
}

#[derive(Clone, Debug)]
pub struct SketchEntity {
    pub id: u64,
    pub geom: SketchGeom,
    pub style: SketchStyle,
}

/// A dimension: text at `anchor` plus leader/extension line segments (plane coords).
#[derive(Clone, Debug)]
pub struct SketchDimension {
    pub id: u64,
    pub anchor: DVec2,
    pub text: String,
    pub lines: Vec<[DVec2; 2]>,
}

#[derive(Clone, Debug, Default)]
pub struct SketchOverlay {
    pub id: u64,
    pub origin: DVec3,
    pub x_dir: DVec3,
    pub y_dir: DVec3,
    pub entities: Vec<SketchEntity>,
    pub dimensions: Vec<SketchDimension>,
    pub visible: bool,
    /// The sketch currently being edited is drawn on top of everything.
    pub active: bool,
    /// Interactive decorations (selection, previews, snaps, constraint glyphs);
    /// empty for sketches not being edited.
    pub decor: super::sketch_decor::SketchDecor,
}

impl SketchOverlay {
    /// Plane (u,v) -> world.
    pub fn to_world(&self, p: DVec2) -> DVec3 {
        self.origin + self.x_dir * p.x + self.y_dir * p.y
    }

    /// World -> plane (u,v) (orthogonal projection).
    pub fn to_plane(&self, p: DVec3) -> DVec2 {
        let d = p - self.origin;
        DVec2::new(d.dot(self.x_dir), d.dot(self.y_dir))
    }

    pub fn normal(&self) -> DVec3 {
        self.x_dir.cross(self.y_dir).normalize_or_zero()
    }

    pub fn bbox(&self) -> BBox3 {
        BBox3::from_points(
            self.entities.iter().flat_map(|e| e.geom.polyline()).map(|p| self.to_world(p)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arc_wraps_and_ends_match() {
        let g = SketchGeom::Arc { center: DVec2::ZERO, radius: 2.0, start: 3.0, end: 1.0 };
        let pts = g.polyline();
        assert!((pts[0] - DVec2::new(3f64.cos(), 3f64.sin()) * 2.0).length() < 1e-9);
        let last = *pts.last().unwrap();
        assert!((last - DVec2::new(1f64.cos(), 1f64.sin()) * 2.0).length() < 1e-9);
    }

    #[test]
    fn plane_roundtrip() {
        let s = SketchOverlay {
            id: 1,
            origin: DVec3::new(1.0, 2.0, 3.0),
            x_dir: DVec3::Y,
            y_dir: DVec3::Z,
            entities: vec![],
            dimensions: vec![],
            visible: true,
            active: false,
            decor: Default::default(),
        };
        let p = DVec2::new(4.0, -1.0);
        assert!((s.to_plane(s.to_world(p)) - p).length() < 1e-12);
    }
}
