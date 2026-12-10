//! Input bodies and computed 2D view geometry.

mod feature_edges;
mod polygon;

pub use feature_edges::{feature_edges_from_mesh, silhouette_edges, MeshAdjacency};
pub use polygon::{loop_area, point_in_loops};

use crate::view::HatchPattern;
use cad_core::{DMat4, DVec2, DVec3};
use cad_mesh::Mesh;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum EdgeKind {
    /// Sharp B-rep edge.
    #[default]
    Sharp,
    /// Smooth (tangent-continuous) B-rep edge; drawn only with `show_tangent`.
    Tangent,
}

/// A B-rep edge as a 3D polyline in body-local coordinates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeatureEdge {
    pub points: Vec<DVec3>,
    pub kind: EdgeKind,
}

/// A thread drawn the ISO 6410 way (thin line at the thread root / major
/// diameter), body-local: start point on the axis, unit direction, radius
/// of the threaded cylinder (`surface_radius`), radius of the thin line
/// and thread length.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThreadMark {
    pub origin: DVec3,
    pub dir: DVec3,
    pub surface_radius: f64,
    pub thin_radius: f64,
    pub length: f64,
}

/// A body to draw: mesh + placement + its B-rep edges.
/// When `edges` is `None` they are derived from the mesh
/// (face-id boundaries and creases, see [`feature_edges_from_mesh`]).
#[derive(Clone, Debug, PartialEq)]
pub struct SourceBody {
    pub mesh: Mesh,
    pub transform: DMat4,
    pub edges: Option<Vec<FeatureEdge>>,
    /// Cosmetic threads of this body.
    pub threads: Vec<ThreadMark>,
}

impl SourceBody {
    pub fn new(mesh: Mesh) -> Self {
        SourceBody { mesh, transform: DMat4::IDENTITY, edges: None, threads: Vec::new() }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Polyline2 {
    pub points: Vec<DVec2>,
}

impl Polyline2 {
    pub fn new(points: Vec<DVec2>) -> Self {
        Polyline2 { points }
    }
    pub fn length(&self) -> f64 {
        self.points.windows(2).map(|w| (w[1] - w[0]).length()).sum()
    }
}

/// Cut face of a section view (even-odd fill rule over `loops`), view-local.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HatchRegion {
    pub loops: Vec<Vec<DVec2>>,
    pub pattern: HatchPattern,
}

impl HatchRegion {
    /// Area under the even-odd rule (loops may be nested).
    pub fn area(&self) -> f64 {
        self.loops
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let probe = l.first().copied().unwrap_or_default();
                let depth = self.loops.iter().enumerate().filter(|(j, o)| *j != i && polygon::point_in_loop(probe, o)).count();
                let a = loop_area(l).abs();
                if depth % 2 == 0 { a } else { -a }
            })
            .sum()
    }

    /// Hatch line segments with `spacing` in the same units as the loops.
    pub fn hatch_lines(&self, spacing: f64) -> Vec<[DVec2; 2]> {
        crate::section::hatch_lines(&self.loops, self.pattern.angle, spacing)
    }
}

/// Result of projecting bodies into a view (view-local model mm).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ViewGeometry {
    /// Visible feature (and tangent, section outline) edges.
    pub visible: Vec<Polyline2>,
    /// Hidden pieces of edges and silhouettes.
    pub hidden: Vec<Polyline2>,
    /// Visible silhouette (contour) lines of smooth surfaces.
    pub silhouettes: Vec<Polyline2>,
    /// Visible thin lines (cosmetic thread roots, ISO 6410); hidden ones go to `hidden`.
    #[serde(default)]
    pub thin: Vec<Polyline2>,
    pub section_hatch_regions: Vec<HatchRegion>,
    /// Optional crop circle (detail views): center and radius, view-local.
    pub crop_circle: Option<(DVec2, f64)>,
}

impl ViewGeometry {
    /// Bounding rectangle (min, max) of all visible content; `None` if empty.
    pub fn bounds(&self) -> Option<(DVec2, DVec2)> {
        let mut it = self
            .visible
            .iter()
            .chain(&self.silhouettes)
            .chain(&self.thin)
            .chain(&self.hidden)
            .flat_map(|p| p.points.iter())
            .chain(self.section_hatch_regions.iter().flat_map(|r| r.loops.iter().flatten()))
            .copied();
        let first = it.next()?;
        let (mut lo, mut hi) = (first, first);
        for p in it {
            lo = lo.min(p);
            hi = hi.max(p);
        }
        if let Some((c, r)) = self.crop_circle {
            lo = lo.min(c - DVec2::splat(r));
            hi = hi.max(c + DVec2::splat(r));
        }
        Some((lo, hi))
    }
}
