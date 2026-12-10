use super::*;
use crate::query::check::open_edge_count;
use cad_core::FaceTag;

#[test]
fn torus_tool_is_watertight() {
    let c = crate::features::primitives::cylinder(1, 5.0, 10.0).unwrap();
    let top = FaceTag::new(1, Role::Primitive, 2, 0);
    let e = c.edges.iter().position(|e| e.tag.a == top || e.tag.b == top).unwrap();
    let chain = build_chain(&c, e);
    assert!(chain.closed);
    let profiles = vec![Profile::Round(1.0); chain.stations.len()];
    let spec = ToolSpec { feature: 9, role: Role::Fillet, profiles, ext: (0.0, 0.0), open: [false; 2], segs: 8, delta: 0.3 };
    let piece = build_tool(&c, &chain, &spec).unwrap();
    let tool = crate::solid::Solid::from_parts(piece.defs, piece.mesh).unwrap();
    assert_eq!(open_edge_count(&tool.mesh), 0);
    let r = cad_mesh::boolean(&c.mesh, &tool.mesh, BoolOp::Difference).unwrap();
    assert_eq!(open_edge_count(&r), 0, "boolean output open");
}

