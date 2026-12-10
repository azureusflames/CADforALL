use super::*;
use cad_core::DVec3;
use cad_mesh::primitives::{cuboid, cylinder};
use cad_mesh::Mesh;

fn plate_with_hole() -> Mesh {
    // 40 x 30 x 10 box minus a vertical Ø10 hole
    let b = cuboid(DVec3::new(-20.0, -15.0, 0.0), DVec3::new(20.0, 15.0, 10.0));
    let h = cylinder(DVec3::new(0.0, 0.0, -1.0), 5.0, 12.0, 64);
    cad_mesh::boolean(&b, &h, cad_mesh::BoolOp::Difference).unwrap()
}

#[test]
fn box_cap_area_is_analytic() {
    let m = cuboid(DVec3::ZERO, DVec3::new(20.0, 10.0, 30.0));
    let spec = SectionSpec::single(ClipPlane::new(DVec3::new(0.0, 0.0, 5.0), DVec3::Z));
    let caps = body_caps(&m, &spec);
    assert_eq!(caps.len(), 1);
    assert!((caps[0].area - 200.0).abs() < 1e-9, "{}", caps[0].area);
    for t in &caps[0].triangles {
        assert!((t[1] - t[0]).cross(t[2] - t[0]).dot(DVec3::Z) > 0.0, "cap faces the viewer side");
    }
    // oblique: plane x = y·tan... use the X-normal cut: 10 x 30
    let spec = SectionSpec::single(ClipPlane::new(DVec3::new(7.0, 0.0, 0.0), -DVec3::X));
    assert!((body_caps(&m, &spec)[0].area - 300.0).abs() < 1e-9);
}

#[test]
fn cap_with_hole_excludes_the_hole() {
    let m = plate_with_hole();
    let spec = SectionSpec::single(ClipPlane::new(DVec3::new(0.0, 0.0, 4.0), DVec3::Z));
    let a = body_caps(&m, &spec)[0].area;
    // polygon hole with 64 segments: area = 0.5·n·r²·sin(2π/n)
    let hole = 0.5 * 64.0 * 25.0 * (std::f64::consts::TAU / 64.0).sin();
    assert!((a - (1200.0 - hole)).abs() < 1e-6, "{a}");
    // section through the hole axis: two 15 - 5 = 10 mm strips, 10 high, minus nothing else
    let spec = SectionSpec::single(ClipPlane::new(DVec3::ZERO, DVec3::Y));
    let a = body_caps(&m, &spec)[0].area;
    assert!((a - 2.0 * 15.0 * 10.0).abs() < 1e-6, "{a}");
}

#[test]
fn box_section_trims_caps() {
    let m = cuboid(DVec3::ZERO, DVec3::splat(10.0));
    let p1 = ClipPlane::new(DVec3::splat(5.0), DVec3::X);
    let p2 = ClipPlane::new(DVec3::splat(5.0), DVec3::Y);
    // keep inside: cap of plane 1 limited to y <= 5 → 5 x 10
    let spec = SectionSpec { planes: vec![p1, p2], mode: SectionMode::KeepInside };
    let caps = body_caps(&m, &spec);
    assert_eq!(caps.len(), 2);
    assert!((caps[0].area - 50.0).abs() < 1e-9);
    assert!((caps[1].area - 50.0).abs() < 1e-9);
    // cut corner: cap of plane 1 is where plane 2 removes (y >= 5) → 5 x 10
    let spec = SectionSpec { planes: vec![p1, p2], mode: SectionMode::CutCorner };
    let caps = body_caps(&m, &spec);
    assert!((caps[0].area - 50.0).abs() < 1e-9);
    // kept volume (clipped mesh + caps forms a closed surface)
    let mut closed = clip_mesh(&m, &spec);
    for c in &caps {
        for t in &c.triangles {
            let b = closed.positions.len() as u32;
            closed.positions.extend_from_slice(t);
            closed.triangles.push([b, b + 1, b + 2]);
            closed.face_ids.push(0);
        }
    }
    assert!((closed.volume() - 750.0).abs() < 1e-6, "{}", closed.volume());
}

#[test]
fn clipping_matches_removes() {
    let spec = SectionSpec { planes: vec![ClipPlane::new(DVec3::ZERO, DVec3::X)], mode: SectionMode::KeepInside };
    let t = [DVec3::new(-1.0, 0.0, 0.0), DVec3::new(1.0, 0.0, 0.0), DVec3::new(0.0, 1.0, 0.0)];
    let pieces = clip_triangle(t, &spec);
    let area: f64 = pieces.iter().map(|p| (p[1] - p[0]).cross(p[2] - p[0]).length() * 0.5).sum();
    assert!((area - 0.5).abs() < 1e-12);
    for p in pieces.iter().flatten() {
        assert!(!spec.removes(*p, 1e-12));
    }
    let lines = clip_polyline(&[DVec3::new(-2.0, 0.0, 0.0), DVec3::new(2.0, 0.0, 0.0), DVec3::new(2.0, 2.0, 0.0), DVec3::new(-2.0, 2.0, 0.0)], &spec);
    assert_eq!(lines.len(), 2);
    assert!((lines[0][1].x).abs() < 1e-12 && (lines[1][0].x).abs() < 1e-12);
}

#[test]
fn hatch_stays_inside_material() {
    let m = plate_with_hole();
    let spec = SectionSpec::single(ClipPlane::new(DVec3::new(0.0, 0.0, 4.0), DVec3::Z));
    let caps = body_caps(&m, &spec);
    let lines = hatch_lines(&caps[0], &spec, 2.0);
    assert!(lines.len() > 20);
    for l in &lines {
        let mid = (l[0] + l[1]) * 0.5;
        assert!(mid.truncate().length() > 4.9 || mid.x.abs() > 4.9, "hatch crosses the hole at {mid:?}");
        assert!((mid.z - 4.0).abs() < 1e-9);
    }
}

#[test]
fn cache_reuses_until_spec_changes() {
    let m = cuboid(DVec3::ZERO, DVec3::splat(10.0));
    let mut cache = CapCache::default();
    let s1 = SectionSpec::single(ClipPlane::new(DVec3::splat(5.0), DVec3::Z));
    let a = cache.get(1, 0, &m, &s1);
    let b = cache.get(1, 0, &m, &s1);
    assert!(std::sync::Arc::ptr_eq(&a, &b));
    let s2 = SectionSpec::single(ClipPlane::new(DVec3::splat(6.0), DVec3::Z));
    let c = cache.get(1, 0, &m, &s2);
    assert!(!std::sync::Arc::ptr_eq(&a, &c));
}
