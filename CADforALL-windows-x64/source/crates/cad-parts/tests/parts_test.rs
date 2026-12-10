//! Every part builds watertight; key dimensions match the standard tables.

use cad_kernel::is_watertight;
use cad_parts::{build_part, PartKind, PartSpec, ThreadDisplay};

fn spec(kind: PartKind, size: &str, length: f64) -> PartSpec {
    PartSpec { kind, size: size.into(), length, thread: ThreadDisplay::Cosmetic, detailed: false }
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn every_kind_and_size_builds_watertight() {
    for k in PartKind::ALL {
        for size in k.sizes() {
            let l = k.default_length(size).unwrap_or(0.0);
            let p = build_part(7, &spec(k, size, l)).unwrap_or_else(|e| panic!("{k:?} {size}: {e}"));
            assert!(is_watertight(&p.solid.mesh), "{k:?} {size} not watertight");
            assert!(p.solid.volume() > 0.0, "{k:?} {size}");
            assert!(p.solid.faces.iter().all(|f| f.tag.feature == 7));
        }
    }
}

#[test]
fn socket_head_cap_screw_dimensions() {
    // ISO 4762 M6: d_k 10, k 6; M3: d_k 5.5, k 3; M10: 16 / 10.
    for (size, dk, k) in [("M3", 5.5, 3.0), ("M6", 10.0, 6.0), ("M10", 16.0, 10.0)] {
        let p = build_part(1, &spec(PartKind::SocketHeadCapScrew, size, 20.0)).unwrap();
        let bb = p.solid.bbox();
        assert!(close(bb.max.x - bb.min.x, dk, 0.01), "{size} head Ø {}", bb.max.x - bb.min.x);
        assert!(close(bb.max.z, k, 1e-6), "{size} head height {}", bb.max.z);
        assert!(close(bb.min.z, -20.0, 1e-6), "{size} length");
        assert_eq!(p.threads.len(), 1);
    }
    // Thread length b = 24 for M6×60, full thread for M6×20.
    let m = build_part(1, &spec(PartKind::SocketHeadCapScrew, "M6", 60.0)).unwrap();
    assert!(close(m.threads[0].length, 24.0, 1e-9));
    let s = build_part(1, &spec(PartKind::SocketHeadCapScrew, "M6", 20.0)).unwrap();
    assert!(close(s.threads[0].length, 20.0, 1e-9));
}

#[test]
fn hex_parts_across_flats_and_heights() {
    // ISO 4032 M8: s 13, m 6.8; corners at s/√3·2 = 15.01 (chamfered ≤ that).
    let n = build_part(1, &spec(PartKind::HexNut, "M8", 0.0)).unwrap();
    let bb = n.solid.bbox();
    assert!(close(bb.max.y - bb.min.y, 13.0, 1e-6), "across flats {}", bb.max.y - bb.min.y);
    assert!(close(bb.max.z, 6.8, 1e-6));
    assert!(bb.max.x - bb.min.x <= 2.0 * 13.0 / 3f64.sqrt() + 1e-6);
    // ISO 7040 M6: total height 8.
    let l = build_part(1, &spec(PartKind::NylonLockNut, "M6", 0.0)).unwrap();
    assert!(close(l.solid.bbox().max.z, 8.0, 1e-6));
    // ISO 4014 M10×60: head k 6.4, s 16, b = 26.
    let b = build_part(1, &spec(PartKind::HexBolt, "M10", 60.0)).unwrap();
    let bb = b.solid.bbox();
    assert!(close(bb.max.z, 6.4, 1e-6) && close(bb.max.y - bb.min.y, 16.0, 1e-6));
    assert!(close(b.threads[0].length, 26.0, 1e-9));
}

#[test]
fn washers_inserts_bearings_pins() {
    // ISO 7089 M6: 6.4 / 12 / 1.6 → volume π/4 (12² − 6.4²) 1.6.
    let w = build_part(1, &spec(PartKind::FlatWasher, "M6", 0.0)).unwrap();
    let v = std::f64::consts::PI / 4.0 * (144.0 - 6.4 * 6.4) * 1.6;
    assert!((w.solid.volume() - v).abs() / v < 0.005, "{} vs {v}", w.solid.volume());
    // 608: 8 × 22 × 7.
    let b = build_part(1, &spec(PartKind::BallBearing, "608", 0.0)).unwrap();
    let bb = b.solid.bbox();
    assert!(close(bb.max.x - bb.min.x, 22.0, 0.01) && close(bb.max.z, 7.0, 1e-6));
    // 6205 detailed: rings + balls, watertight, bore 25.
    let mut d = spec(PartKind::BallBearing, "6205", 0.0);
    d.detailed = true;
    let db = build_part(1, &d).unwrap();
    assert!(is_watertight(&db.solid.mesh));
    let (_, n) = cad_parts::build::bearings::balls(&cad_parts::build::bearings::row(&d).unwrap());
    assert!(db.solid.faces.len() >= n, "ball faces");
    // Dowel Ø4 × 20.
    let p = build_part(1, &spec(PartKind::DowelPin, "4", 20.0)).unwrap();
    let bb = p.solid.bbox();
    assert!(close(bb.max.x - bb.min.x, 4.0, 0.01) && close(bb.min.z, -20.0, 1e-9) && close(bb.max.z, 0.0, 1e-9));
    // M3 insert: OD 4.6, top flush at z = 0.
    let i = build_part(1, &spec(PartKind::HeatSetInsert, "M3", 5.0)).unwrap();
    let bb = i.solid.bbox();
    assert!(close(bb.max.x - bb.min.x, 4.6, 0.01) && close(bb.max.z, 0.0, 1e-9) && close(bb.min.z, -5.0, 1e-9));
}

#[test]
fn imperial_parts_convert_inches() {
    // 1/4-20 SHCS: head 0.375" = 9.525 mm, height 0.25" = 6.35 mm.
    let s = build_part(1, &spec(PartKind::UncSocketHeadCapScrew, "1/4-20", 19.05)).unwrap();
    let bb = s.solid.bbox();
    assert!(close(bb.max.x - bb.min.x, 9.525, 0.01) && close(bb.max.z, 6.35, 1e-6));
    assert!(close(s.threads[0].pitch, 1.27, 1e-9));
    let n = build_part(1, &spec(PartKind::UncHexNut, "1/4-20", 0.0)).unwrap();
    assert!(close(n.solid.bbox().max.y - n.solid.bbox().min.y, 11.1125, 1e-6));
}

#[test]
fn modeled_threads_are_watertight_and_remove_material() {
    for (kind, size, l) in [(PartKind::SocketHeadCapScrew, "M5", 16.0), (PartKind::HexNut, "M6", 0.0), (PartKind::SetScrew, "M4", 8.0)] {
        let c = build_part(3, &spec(kind, size, l)).unwrap();
        let mut ms = spec(kind, size, l);
        ms.thread = ThreadDisplay::Modeled;
        let m = build_part(3, &ms).unwrap();
        assert!(is_watertight(&m.solid.mesh), "{kind:?}");
        assert!(m.solid.volume() < c.solid.volume() - 0.5, "{kind:?}: {} vs {}", m.solid.volume(), c.solid.volume());
    }
}

#[test]
fn spec_serde_roundtrip() {
    let s = spec(PartKind::CountersunkScrew, "M4", 12.0);
    let j = serde_json::to_string(&s).unwrap();
    assert_eq!(serde_json::from_str::<PartSpec>(&j).unwrap(), s);
    let f = cad_parts::FitPreset::Iso(cad_parts::IsoFit::H7p6);
    assert_eq!(serde_json::from_str::<cad_parts::FitPreset>(&serde_json::to_string(&f).unwrap()).unwrap(), f);
}

#[test]
fn bad_sizes_are_reported() {
    assert!(build_part(1, &spec(PartKind::HexNut, "M7", 0.0)).is_err());
    assert!(build_part(1, &spec(PartKind::SocketHeadCapScrew, "M6", 0.0)).is_err());
    assert!(build_part(1, &spec(PartKind::CountersunkScrew, "M6", 3.0)).is_err());
}
