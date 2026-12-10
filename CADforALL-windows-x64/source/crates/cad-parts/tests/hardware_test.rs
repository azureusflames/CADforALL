//! Hardware library expansion (ADR-035): every new kind × size × length
//! extreme builds watertight, key dimensions match the tables, modeled
//! threads, info lines, serde, keyword aliases.

use cad_kernel::is_watertight;
use cad_parts::{build_part, part_info, PartKind, PartSpec, ThreadDisplay};

fn spec(kind: PartKind, size: &str, length: f64) -> PartSpec {
    PartSpec { kind, size: size.into(), length, thread: ThreadDisplay::Cosmetic, detailed: false }
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

const NEW: [PartKind; 21] = [
    PartKind::HexFlangeBolt,
    PartKind::ThumbScrew,
    PartKind::PlasticScrewPan,
    PartKind::PlasticScrewCountersunk,
    PartKind::SquareNut,
    PartKind::SquareNutThin,
    PartKind::FlangeNut,
    PartKind::TSlotNutHammer,
    PartKind::TSlotNutBlock,
    PartKind::WingNut,
    PartKind::CapNut,
    PartKind::StandoffMaleFemale,
    PartKind::StandoffFemaleFemale,
    PartKind::ThreadedRod,
    PartKind::ShaftCollar,
    PartKind::CirclipExternal,
    PartKind::CirclipInternal,
    PartKind::EClip,
    PartKind::UncButtonHeadScrew,
    PartKind::UncFlatHeadScrew,
    PartKind::UncNylonLockNut,
];

/// (extent x, extent y, z min, z max) of the bounding box.
fn bb(kind: PartKind, size: &str, l: f64) -> (f64, f64, f64, f64) {
    let p = build_part(1, &spec(kind, size, l)).unwrap_or_else(|e| panic!("{kind:?} {size}: {e}"));
    let b = p.solid.bbox();
    (b.max.x - b.min.x, b.max.y - b.min.y, b.min.z, b.max.z)
}

#[test]
fn every_new_kind_size_and_length_extreme_is_watertight() {
    for k in NEW {
        assert!(PartKind::ALL.contains(&k), "{k:?} missing from ALL");
        for size in k.sizes() {
            let ls: Vec<f64> = if k.has_length() {
                let l = k.lengths(size);
                assert!(!l.is_empty(), "{k:?} {size}");
                // Skip the 1000 mm rod in the sweep (same geometry, slow to compare).
                vec![l[0].mm, l[l.len() - 1].mm.min(300.0)]
            } else {
                vec![0.0]
            };
            for l in ls {
                let p = build_part(9, &spec(k, size, l)).unwrap_or_else(|e| panic!("{k:?} {size} l={l}: {e}"));
                assert!(is_watertight(&p.solid.mesh), "{k:?} {size} l={l} not watertight");
                assert!(p.solid.volume() > 0.0, "{k:?} {size}");
                assert!(p.solid.faces.iter().all(|f| f.tag.feature == 9));
                assert_eq!(p.threads.is_empty(), !k.has_thread(), "{k:?} thread marks");
            }
        }
    }
}

#[test]
fn small_sizes_added() {
    // ISO 4762 M1.6: d_k 3.0, k 1.6.
    let (x, _, _, z1) = bb(PartKind::SocketHeadCapScrew, "M1.6", 5.0);
    assert!(close(x, 3.0, 0.01) && close(z1, 1.6, 1e-6));
    // ISO 7380 M2 (manufacturer): d_k 3.5, k 1.3 (the socket removes the
    // dome's apex, so the top is a little lower).
    let (x, _, _, z1) = bb(PartKind::ButtonHeadScrew, "M2", 6.0);
    assert!(close(x, 3.5, 0.01) && z1 <= 1.3 + 1e-6 && z1 > 0.85 * 1.3, "{x} {z1}");
    // ISO 10642 M2.5: top at 0, head Ø 5.5.
    let (x, _, z0, z1) = bb(PartKind::CountersunkScrew, "M2.5", 8.0);
    assert!(close(x, 5.5, 0.1) && close(z1, 0.0, 1e-9) && close(z0, -8.0, 1e-9));
    // ISO 4032 M1.6: s 3.2, m 1.3; ISO 7089 M1.6 OD 4; DIN 985 M2.5 h 3.8.
    let (_, y, _, z1) = bb(PartKind::HexNut, "M1.6", 0.0);
    assert!(close(y, 3.2, 1e-6) && close(z1, 1.3, 1e-6));
    assert!(close(bb(PartKind::FlatWasher, "M1.6", 0.0).0, 4.0, 0.01));
    assert!(close(bb(PartKind::NylonLockNut, "M2.5", 0.0).3, 3.8, 1e-6));
    for s in ["M1.6", "M2", "M2.5"] {
        assert!(PartKind::SetScrew.sizes().contains(&s));
    }
    assert!(PartKind::HeatSetInsert.sizes().contains(&"M10"));
    assert_eq!(PartKind::UncSocketHeadCapScrew.sizes()[0], "#2-56");
}

#[test]
fn nut_dimensions_match_tables() {
    // ISO 4161 M8: flange 17.9, height 8.
    let (x, _, z0, z1) = bb(PartKind::FlangeNut, "M8", 0.0);
    assert!(close(x, 17.9, 0.02) && close(z0, 0.0, 1e-9) && close(z1, 8.0, 1e-6));
    // DIN 557 M6: 10 × 10 × 5; DIN 562 M3: 5.5 × 1.8.
    let (x, y, _, z1) = bb(PartKind::SquareNut, "M6", 0.0);
    assert!(close(x, 10.0, 1e-6) && close(y, 10.0, 1e-6) && close(z1, 5.0, 1e-6));
    let (x, _, _, z1) = bb(PartKind::SquareNutThin, "M3", 0.0);
    assert!(close(x, 5.5, 1e-6) && close(z1, 1.8, 1e-6));
    // DIN 1587 M8: s 13, h 15.
    let (_, y, _, z1) = bb(PartKind::CapNut, "M8", 0.0);
    assert!(close(y, 13.0, 1e-6) && close(z1, 15.0, 1e-3));
    // DIN 315 M6: span 33, height 17, hub Ø 13.
    let (x, y, _, z1) = bb(PartKind::WingNut, "M6", 0.0);
    assert!(close(x, 33.0, 1e-6) && close(z1, 17.0, 1e-6) && close(y, 13.0, 0.02), "{x} {y} {z1}");
    // T-slot nut 2020 M5: 10 wide, 10 long, 1.5 + 2.8 below the face.
    for k in [PartKind::TSlotNutHammer, PartKind::TSlotNutBlock] {
        let (x, y, z0, z1) = bb(k, "2020 M5", 0.0);
        assert!(close(x, 10.0, 1e-6) && close(y, 10.0, 1e-6) && close(z0, -4.3, 1e-6) && close(z1, 0.0, 1e-9), "{k:?}");
    }
    // UNC nylon lock nut 1/4-20: F 7/16", total 0.281".
    let (_, y, _, z1) = bb(PartKind::UncNylonLockNut, "1/4-20", 0.0);
    assert!(close(y, 11.1125, 1e-6) && close(z1, 0.281 * 25.4, 1e-6));
}

#[test]
fn screw_dimensions_match_tables() {
    // ISO 4162 M8×30: flange 17, head 8.5, b = 22.
    let (x, _, z0, z1) = bb(PartKind::HexFlangeBolt, "M8", 30.0);
    assert!(close(x, 17.0, 0.02) && close(z0, -30.0, 1e-9) && close(z1, 8.5, 1e-6));
    let p = build_part(1, &spec(PartKind::HexFlangeBolt, "M8", 50.0)).unwrap();
    assert!(close(p.threads[0].length, 22.0, 1e-9));
    // DIN 464 M4: knurl 16, head 9.5.
    let (x, _, _, z1) = bb(PartKind::ThumbScrew, "M4", 10.0);
    assert!(close(x, 16.0, 0.02) && close(z1, 9.5, 1e-6));
    // PT pan 3.0: head 6.0 × 2.2; csk: top at z = 0.
    let (x, _, _, z1) = bb(PartKind::PlasticScrewPan, "3.0", 10.0);
    assert!(close(x, 6.0, 0.02) && close(z1, 2.2, 1e-6));
    assert!(close(bb(PartKind::PlasticScrewCountersunk, "3.0", 10.0).3, 0.0, 1e-9));
    // ASME B18.3 button 1/4-20: head 0.437", H 0.132".
    let (x, _, _, z1) = bb(PartKind::UncButtonHeadScrew, "1/4-20", 12.7);
    assert!(close(x, 0.437 * 25.4, 0.02) && z1 <= 0.132 * 25.4 + 1e-6 && z1 > 0.85 * 0.132 * 25.4, "{x} {z1}");
    // Flat head 1/4-20: head 0.531", top at 0, length overall.
    let (x, _, z0, z1) = bb(PartKind::UncFlatHeadScrew, "1/4-20", 25.4);
    assert!(close(x, 0.531 * 25.4, 0.2) && close(z1, 0.0, 1e-9) && close(z0, -25.4, 1e-9));
}

#[test]
fn hardware_dimensions_match_tables() {
    // M3 male-female standoff, body 10: s 5.5, stud 6 below.
    let (_, y, z0, z1) = bb(PartKind::StandoffMaleFemale, "M3", 10.0);
    assert!(close(y, 5.5, 1e-6) && close(z0, -6.0, 1e-9) && close(z1, 10.0, 1e-9));
    let (_, _, z0, z1) = bb(PartKind::StandoffFemaleFemale, "M3", 10.0);
    assert!(close(z0, 0.0, 1e-9) && close(z1, 10.0, 1e-9));
    // Threaded rod M8 × 250 (any length).
    let (x, _, z0, z1) = bb(PartKind::ThreadedRod, "M8", 250.0);
    assert!(close(x, 8.0, 0.01) && close(z0, -250.0, 1e-9) && close(z1, 0.0, 1e-9));
    // DIN 705 collar 8: OD 16, width 8, radial hole removes material.
    let c = build_part(1, &spec(PartKind::ShaftCollar, "8", 0.0)).unwrap();
    let b = c.solid.bbox();
    assert!(close(b.max.y - b.min.y, 16.0, 0.01) && close(b.max.z, 8.0, 1e-9));
    let ring = std::f64::consts::PI / 4.0 * (256.0 - 64.0) * 8.0;
    assert!(c.solid.volume() < ring * 0.99);
    // DIN 471 10: thickness 1, within the lug radius; DIN 472 20 OD ≈ free Ø 21.5.
    let (x, y, z0, z1) = bb(PartKind::CirclipExternal, "10", 0.0);
    assert!(close(z0, 0.0, 1e-9) && close(z1, 1.0, 1e-9) && x <= 9.3 + 2.0 * 3.3 + 1e-6 && y > 9.3);
    let (x, y, _, z1) = bb(PartKind::CirclipInternal, "20", 0.0);
    assert!(close(z1, 1.0, 1e-9) && x <= 21.5 + 1e-6 && close(y, 21.5, 0.05), "{x} {y}");
    // DIN 6799 E-clip 4: OD 9.3 across y, thickness 0.7.
    let (_, y, _, z1) = bb(PartKind::EClip, "4", 0.0);
    assert!(close(y, 9.3, 0.05) && close(z1, 0.7, 1e-9));
}

#[test]
fn modeled_threads_on_new_parts() {
    for (kind, size, l) in [
        (PartKind::HexFlangeBolt, "M6", 16.0),
        (PartKind::FlangeNut, "M6", 0.0),
        (PartKind::CapNut, "M8", 0.0),
        (PartKind::SquareNut, "M6", 0.0),
        (PartKind::TSlotNutHammer, "2020 M5", 0.0),
        (PartKind::StandoffMaleFemale, "M3", 10.0),
        (PartKind::ThreadedRod, "M6", 20.0),
        (PartKind::PlasticScrewPan, "3.0", 10.0),
        (PartKind::UncFlatHeadScrew, "#10-24", 12.7),
        (PartKind::UncNylonLockNut, "#10-24", 0.0),
    ] {
        let c = build_part(3, &spec(kind, size, l)).unwrap();
        let mut ms = spec(kind, size, l);
        ms.thread = ThreadDisplay::Modeled;
        let m = build_part(3, &ms).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
        assert!(is_watertight(&m.solid.mesh), "{kind:?}");
        assert!(m.solid.volume() < c.solid.volume() - 0.05, "{kind:?}: {} vs {}", m.solid.volume(), c.solid.volume());
    }
}

fn info(kind: PartKind, size: &str, l: f64) -> Vec<(String, Option<f64>)> {
    part_info(&spec(kind, size, l)).unwrap().into_iter().map(|i| (i.label, i.mm)).collect()
}

fn value(lines: &[(String, Option<f64>)], label: &str) -> Option<f64> {
    lines.iter().find(|l| l.0 == label).and_then(|l| l.1)
}

#[test]
fn info_lines_and_hole_hooks() {
    for k in NEW {
        let s = k.default_size();
        assert!(!info(k, s, k.default_length(s).unwrap_or(0.0)).is_empty(), "{k:?}");
    }
    let c = info(PartKind::CirclipExternal, "20", 0.0);
    assert_eq!(value(&c, "Groove Ø"), Some(19.0));
    assert_eq!(value(&c, "Groove width"), Some(1.3));
    let e = info(PartKind::EClip, "6", 0.0);
    assert_eq!(value(&e, "Groove width"), Some(0.74));
    // Counterbore / countersink from the Hole feature tables.
    assert_eq!(value(&info(PartKind::SocketHeadCapScrew, "M6", 20.0), "Counterbore Ø"), Some(11.0));
    assert_eq!(value(&info(PartKind::ButtonHeadScrew, "M2", 6.0), "Counterbore Ø"), Some(4.5));
    assert_eq!(value(&info(PartKind::CountersunkScrew, "M2.5", 8.0), "Countersink Ø"), Some(5.7));
    assert_eq!(value(&info(PartKind::SocketHeadCapScrew, "M1.6", 5.0), "Clearance hole (ISO 273)"), Some(1.8));
    assert_eq!(value(&info(PartKind::PlasticScrewPan, "3.0", 10.0), "Pilot hole in plastic (≈0.8 d)"), Some(2.4));
}

#[test]
fn serde_and_keywords() {
    for k in NEW {
        let s = PartSpec::new(k);
        let j = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<PartSpec>(&j).unwrap(), s);
        assert_eq!(PartKind::from_keyword(k.keyword()), Some(k));
    }
    for (alias, k) in [
        ("DIN 6921", PartKind::HexFlangeBolt),
        ("ISO 4161", PartKind::FlangeNut),
        ("DIN 985", PartKind::NylonLockNut),
        ("acorn nut", PartKind::CapNut),
        ("t-nut", PartKind::TSlotNutHammer),
        ("DIN 471", PartKind::CirclipExternal),
        ("e-clip", PartKind::EClip),
        ("standoff", PartKind::StandoffMaleFemale),
        ("threaded rod", PartKind::ThreadedRod),
        ("DIN 315", PartKind::WingNut),
        ("DIN 464", PartKind::ThumbScrew),
    ] {
        assert_eq!(PartKind::from_keyword(alias), Some(k), "{alias}");
    }
    assert_eq!(PartSpec::new(PartKind::TSlotNutHammer).designation(), "T-nut hammer 2020 M5");
}
