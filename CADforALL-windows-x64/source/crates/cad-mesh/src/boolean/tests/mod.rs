//! Boolean test-suite (analytic volumes + watertightness).

mod basic;
mod coplanar;
mod robustness;
mod stress;

use crate::{boolean, topology, BoolOp, Mesh};

/// Asserts closed + manifold + volume, returns the mesh.
pub fn check(a: &Mesh, b: &Mesh, op: BoolOp, vol: f64, tol: f64) -> Mesh {
    let r = boolean(a, b, op).expect("boolean failed");
    let be = topology::boundary_edges(&r);
    assert!(be.is_empty(), "{op:?}: {} boundary edges, e.g. {:?}", be.len(), &be[..be.len().min(6)]);
    assert!(topology::is_manifold(&r), "{op:?}: not manifold");
    let v = r.volume();
    assert!((v - vol).abs() <= tol, "{op:?}: volume {v} expected {vol}");
    r
}

/// Area of a regular n-gon with circumradius r.
pub fn ngon_area(r: f64, n: usize) -> f64 {
    0.5 * n as f64 * r * r * (std::f64::consts::TAU / n as f64).sin()
}
