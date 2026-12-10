//! Hidden line removal.
//!
//! 1. Project front-facing triangles (and planar section caps) as occluders,
//!    bucketed in a uniform grid.
//! 2. Project feature edges and mesh silhouette edges into segments.
//! 3. Split every segment where it crosses occluder outlines (found by grid
//!    traversal) and classify each piece by a depth test at its midpoint.
//! 4. Remove collinear overlaps (visible beats silhouette beats hidden) and
//!    chain pieces into polylines.

mod classify;
mod grid;
pub mod merge;
mod occluders;
mod threads;

use crate::geometry::{silhouette_edges, EdgeKind, FeatureEdge, MeshAdjacency, Polyline2, ThreadMark, ViewGeometry};
use crate::view::ViewFrame;
use cad_core::{DVec2, DVec3};
use cad_mesh::Mesh;
use classify::{classify, Context, Seg};
use merge::{chain, merge_pieces, Piece};
pub use occluders::{Cap, Tri2};

/// World-space input of one view computation.
#[derive(Clone, Debug, Default)]
pub struct HlrScene {
    /// All bodies merged, in world coordinates.
    pub mesh: Mesh,
    /// Feature edges in world coordinates.
    pub edges: Vec<FeatureEdge>,
    /// Planar caps (section faces) given as world loops.
    pub caps: Vec<Vec<Vec<DVec3>>>,
    /// Cosmetic threads in world coordinates.
    pub threads: Vec<ThreadMark>,
}

#[derive(Clone, Copy, Debug)]
pub struct HlrOptions {
    pub show_hidden: bool,
    pub show_tangent: bool,
    pub silhouettes: bool,
}

impl Default for HlrOptions {
    fn default() -> Self {
        HlrOptions { show_hidden: true, show_tangent: true, silhouettes: true }
    }
}

/// Distance from `p` to segment a–b.
pub(crate) fn segment_distance(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let d = b - a;
    let t = if d.length_squared() > 0.0 { ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    (a + d * t - p).length()
}

/// Run hidden-line removal for one view frame. 2D output is relative to `anchor`.
pub fn compute(scene: &HlrScene, frame: &ViewFrame, anchor: DVec3, opts: &HlrOptions) -> ViewGeometry {
    let mesh = &scene.mesh;
    let proj: Vec<DVec2> = mesh.positions.iter().map(|p| frame.project(*p, anchor)).collect();
    let depth: Vec<f64> = mesh.positions.iter().map(|p| frame.depth(*p, anchor)).collect();
    let scale = cad_core::BBox3::from_points(mesh.positions.iter().copied()).diagonal().max(1e-9);
    let (eps, eps_depth) = (1e-9 * scale, 1e-7 * scale);

    let tris: Vec<Tri2> = mesh
        .triangles
        .iter()
        .filter_map(|t| {
            let i = t.map(|v| v as usize);
            Tri2::new([proj[i[0]], proj[i[1]], proj[i[2]]], [depth[i[0]], depth[i[1]], depth[i[2]]], 1e-12 * scale * scale)
        })
        .collect();
    let caps: Vec<Cap> = scene
        .caps
        .iter()
        .filter(|loops| !loops.is_empty() && !loops[0].is_empty())
        .map(|loops| {
            let d = frame.depth(loops[0][0], anchor);
            Cap::new(loops.iter().map(|l| l.iter().map(|p| frame.project(*p, anchor)).collect()).collect(), d)
        })
        .collect();
    let grid = grid::Grid::build(&tris, eps * 10.0);
    let ctx = Context { tris: &tris, caps: &caps, grid: &grid, eps, eps_depth };

    let mut segs: Vec<(Seg, bool)> = Vec::new();
    let mut push = |a: DVec3, b: DVec3, silhouette: bool| {
        let seg = Seg { a: frame.project(a, anchor), b: frame.project(b, anchor), da: frame.depth(a, anchor), db: frame.depth(b, anchor) };
        if (seg.b - seg.a).length() > eps * 10.0 {
            segs.push((seg, silhouette));
        }
    };
    for e in &scene.edges {
        if e.kind == EdgeKind::Tangent && !opts.show_tangent {
            continue;
        }
        for w in e.points.windows(2) {
            push(w[0], w[1], false);
        }
    }
    if opts.silhouettes {
        let adj = MeshAdjacency::new(mesh);
        for [a, b] in silhouette_edges(mesh, &adj, frame.dir) {
            push(a, b, true);
        }
    }

    let mut stamp = vec![u32::MAX; tris.len()];
    let mut pieces = Vec::new();
    for (k, (seg, silhouette)) in segs.iter().enumerate() {
        for (t0, t1, hidden) in classify(&ctx, seg, &mut stamp, k as u32) {
            if hidden && !opts.show_hidden {
                continue;
            }
            let prio = if hidden { 2 } else if *silhouette { 1 } else { 0 };
            let d = seg.b - seg.a;
            pieces.push(Piece { a: seg.a + d * t0, b: seg.a + d * t1, prio });
        }
    }
    let [vis, sil, hid] = merge_pieces(&pieces, 1e-7, eps * 100.0);
    let to_lines = |s: &[[DVec2; 2]]| chain(s, eps * 100.0, 0.6).into_iter().map(Polyline2::new).collect::<Vec<_>>();
    let mut g = ViewGeometry { visible: to_lines(&vis), silhouettes: to_lines(&sil), hidden: to_lines(&hid), ..Default::default() };
    threads::add_threads(&ctx, &scene.threads, frame, anchor, opts, &mut stamp, segs.len() as u32, &mut g);
    g
}
