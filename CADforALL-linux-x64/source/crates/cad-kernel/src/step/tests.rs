use super::*;
use crate::features::primitives;
use std::collections::HashSet;

/// Every referenced entity id is defined exactly once.
fn check_refs(text: &str) {
    let mut defined = HashSet::new();
    let mut refs = Vec::new();
    for line in text.lines().filter(|l| l.starts_with('#')) {
        let (id, body) = line.split_once('=').unwrap();
        assert!(defined.insert(id[1..].parse::<usize>().unwrap()), "duplicate {id}");
        let b = body.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'#' {
                let j = (i + 1..b.len()).find(|&k| !b[k].is_ascii_digit()).unwrap_or(b.len());
                refs.push(body[i + 1..j].parse::<usize>().unwrap());
                i = j;
            } else {
                i += 1;
            }
        }
    }
    for r in refs {
        assert!(defined.contains(&r), "dangling #{r}");
    }
    assert!(text.starts_with("ISO-10303-21;") && text.trim_end().ends_with("END-ISO-10303-21;"));
}

#[test]
fn box_is_exact() {
    let b = primitives::box_solid(1, 1.0, 2.0, 3.0).unwrap();
    assert!(step_is_exact(&b));
    let t = step_export_solid("box", &b);
    check_refs(&t);
    assert_eq!(t.matches("ADVANCED_FACE(").count(), 6);
    assert_eq!(t.matches("EDGE_CURVE(").count(), 12);
    assert_eq!(t.matches("VERTEX_POINT(").count(), 8);
}

#[test]
fn cylinder_gets_seam() {
    let c = primitives::cylinder(1, 2.0, 5.0).unwrap();
    assert!(step_is_exact(&c));
    let t = step_export_solid("cyl", &c);
    check_refs(&t);
    assert_eq!(t.matches("CYLINDRICAL_SURFACE(").count(), 1);
    assert_eq!(t.matches("CIRCLE(").count(), 2);
    // Two circles + one seam.
    assert_eq!(t.matches("EDGE_CURVE(").count(), 3);
    let k = primitives::cone(1, 3.0, 1.0, 2.0).unwrap();
    let t = step_export_solid("cone", &k);
    check_refs(&t);
    assert!(t.contains("CONICAL_SURFACE("));
}

#[test]
fn sphere_is_exact_and_meshes_fall_back_to_facets() {
    let s = primitives::sphere(1, 2.0).unwrap();
    assert!(step_is_exact(&s));
    let t = step_export_solid("sphere", &s);
    check_refs(&t);
    assert_eq!(t.matches("SPHERICAL_SURFACE(").count(), 1);
    // A smooth body imported from a mesh has no exact surface at all
    // (an imported box would get exact planes).
    let m = crate::ops::import::from_mesh(7, &s.mesh);
    assert!(!step_has_exact_faces(&m));
    let t = step_export(&[("sphere", &s), ("mesh", &m)]);
    check_refs(&t);
    assert!(t.contains("FACETED_BREP("));
    assert!(t.contains("MANIFOLD_SOLID_BREP("));
    assert_eq!(t.matches("PRODUCT(").count(), 2);
}

#[test]
fn boolean_faces_stay_exact_with_shared_edges() {
    let b = primitives::box_solid(1, 4.0, 4.0, 2.0).unwrap();
    let c = primitives::cylinder(2, 1.0, 4.0).unwrap().transformed(&cad_core::DMat4::from_translation(cad_core::DVec3::new(0.0, 0.0, -1.0)));
    let d = crate::boolean(&b, &c, crate::BoolOp::Difference).unwrap();
    let r = step_report(&d);
    assert_eq!((r.exact_faces, r.faces), (7, 7), "{r:?}");
    let t = step_export_solid("plate", &d);
    check_refs(&t);
    // Two hole circles + seam + 12 box edges; each EDGE_CURVE referenced by exactly two faces.
    assert_eq!(t.matches("EDGE_CURVE(").count(), 15);
    let edge_ids: Vec<String> = t.lines().filter(|l| l.contains("=EDGE_CURVE(")).map(|l| l.split('=').next().unwrap().to_string()).collect();
    for id in edge_ids {
        let uses = t.lines().filter(|l| l.contains("ORIENTED_EDGE(") && l.ends_with(&format!("{id},.T.);")) || l.contains("ORIENTED_EDGE(") && l.ends_with(&format!("{id},.F.);"))).count();
        assert_eq!(uses, 2, "edge {id} used {uses} times");
    }
}
