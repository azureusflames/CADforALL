//! Solid generators: gears (every type) and screw threads.

pub mod bevel_solid;
pub mod gear_solid;
pub mod helix;
pub mod loft;
pub mod sample;
pub mod stack;
pub mod thread_solid;
pub mod worm_wheel;

pub use gear_solid::{build_gear, gear_region};
pub use sample::Tol;
pub use stack::{stack_solid, Motion, Stack};
pub use thread_solid::{build_thread_tool, ThreadTool};

use cad_core::DMat4;
use cad_kernel::Solid;

/// Move a solid by a rigid transform without re-deriving its topology
/// (`Solid::transformed` rebuilds faces and re-votes orientations, which is
/// slow for many fitted faces). Falls back to it for reflections/scaling.
pub fn place(s: &Solid, m: &DMat4) -> Solid {
    let lin = cad_core::DMat3::from_mat4(*m);
    if (lin.determinant() - 1.0).abs() > 1e-9 {
        return s.transformed(m);
    }
    let mut out = s.clone();
    for f in &mut out.faces {
        f.surface = f.surface.transformed(m);
    }
    for e in &mut out.edges {
        e.curve = e.curve.transformed(m);
        for p in &mut e.points {
            *p = m.transform_point3(*p);
        }
    }
    for v in &mut out.vertices {
        *v = m.transform_point3(*v);
    }
    out.mesh = s.mesh.transformed(m);
    out
}
