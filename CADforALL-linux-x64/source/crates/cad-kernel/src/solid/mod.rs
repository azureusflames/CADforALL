//! The B-rep [`Solid`]: faces with exact surfaces and persistent tags, edges
//! with curves, vertices, and a cached watertight tessellation whose
//! `face_ids` index [`Solid::faces`].

mod build;
pub(crate) mod components;
pub(crate) mod fit;
pub(crate) mod topology;
pub(crate) mod weld;

pub use build::FaceDef;
pub(crate) use weld::Welder;

use cad_core::{BBox3, DMat4, DVec3, EdgeTag, FaceTag};
use cad_geom::{Curve3, Surface};
use cad_mesh::Mesh;
use serde::{Deserialize, Serialize};

/// A use of an edge in a face boundary loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrientedEdge {
    pub edge: usize,
    /// True if the loop traverses the edge in the direction of `Edge::points`.
    pub forward: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Face {
    pub tag: FaceTag,
    pub surface: Surface,
    /// True if the surface's natural normal points *into* the material.
    pub reversed: bool,
    /// Boundary loops (counter-clockwise seen from outside around the face
    /// material). Empty for closed faces (e.g. a full sphere).
    pub loops: Vec<Vec<OrientedEdge>>,
}

impl Face {
    /// Outward unit normal at the surface point closest to `p` (None for
    /// faceted faces).
    pub fn outward_normal_at(&self, p: DVec3) -> Option<DVec3> {
        let n = self.surface.normal_at_point(p)?;
        Some(if self.reversed { -n } else { n })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    pub tag: EdgeTag,
    /// Fitted exact curve (Line / Arc) or a polyline.
    pub curve: Curve3,
    /// Sampled points, in the direction `faces[0]` traverses the edge.
    pub points: Vec<DVec3>,
    /// The two adjacent faces (indices into `Solid::faces`); `faces[0]`
    /// traverses the edge forward (material on its left seen from outside).
    pub faces: [usize; 2],
    /// Indices into `Solid::vertices` (None for closed edges).
    pub vertices: [Option<usize>; 2],
}

impl Edge {
    pub fn is_closed(&self) -> bool {
        self.vertices[0].is_none()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Solid {
    pub faces: Vec<Face>,
    pub edges: Vec<Edge>,
    pub vertices: Vec<DVec3>,
    /// Watertight tessellation; `face_ids[i]` indexes `faces`.
    pub mesh: Mesh,
    /// True when every face boundary is exact (untouched feature output);
    /// enables exact STEP export.
    pub exact: bool,
}

impl Solid {
    pub fn is_empty(&self) -> bool {
        self.mesh.triangles.is_empty()
    }
    pub fn bbox(&self) -> BBox3 {
        self.mesh.bbox()
    }
    pub fn faces(&self) -> &[Face] {
        &self.faces
    }
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }
    pub fn vertices(&self) -> &[DVec3] {
        &self.vertices
    }
    pub fn face(&self, tag: FaceTag) -> Option<&Face> {
        self.faces.iter().find(|f| f.tag == tag)
    }
    pub fn face_index(&self, tag: FaceTag) -> Option<usize> {
        self.faces.iter().position(|f| f.tag == tag)
    }
    pub fn edge(&self, tag: EdgeTag) -> Option<&Edge> {
        self.edges.iter().find(|e| e.tag == tag)
    }
    pub fn edge_index(&self, tag: EdgeTag) -> Option<usize> {
        self.edges.iter().position(|e| e.tag == tag)
    }
    pub fn volume(&self) -> f64 {
        self.mesh.volume()
    }

    /// Copy transformed by a similarity transform (tags unchanged).
    pub fn transformed(&self, m: &DMat4) -> Solid {
        let defs: Vec<FaceDef> =
            self.faces.iter().map(|f| FaceDef { tag: f.tag, surface: f.surface.transformed(m) }).collect();
        let mesh = self.mesh.transformed(m);
        let mut s = Solid::from_parts(defs, mesh).unwrap_or_default();
        s.exact = self.exact;
        s
    }

    /// Copy with face tags rewritten by `f` (edges are re-derived).
    pub fn retagged(&self, f: impl Fn(FaceTag) -> FaceTag) -> Solid {
        let defs: Vec<FaceDef> = self.faces.iter().map(|x| FaceDef { tag: f(x.tag), surface: x.surface.clone() }).collect();
        let mut s = Solid::from_parts(defs, self.mesh.clone()).unwrap_or_default();
        s.exact = self.exact;
        s
    }
}
