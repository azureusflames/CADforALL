//! Hole dialog: headless layout (fields per type, derived table values),
//! preselection of a face, conversion and round trip.

use super::ui_tests::painted_text;
use super::*;
use crate::backend::model::demo_model;
use cad_core::Role;
use cad_model::feature::*;
use cad_model::FaceRef;

fn with(set: &[(&str, usize)], flags: &[(&str, bool)]) -> String {
    let mut d = hole::dialog();
    for (k, i) in set {
        fields::set_choice(&mut d, k, *i);
    }
    for (k, b) in flags {
        fields::set_flag(&mut d, k, *b);
    }
    hole_refresh::refresh(&mut d);
    painted_text(&mut d)
}

#[test]
fn hole_dialog_fields_and_derived_values() {
    let simple = with(&[], &[]);
    for want in ["Hole", "Placement", "Type", "Simple", "Purpose", "Clearance", "Size", "M6", "Fit", "Hole Ø6.6", "End", "Drill point angle"] {
        assert!(simple.contains(want), "simple dialog lacks {want:?}:\n{simple}");
    }
    for absent in ["Screw head", "Counterbore Ø", "Tap depth", "Automatic tap depth"] {
        assert!(!simple.contains(absent), "simple dialog shows {absent:?}");
    }
    let cbore = with(&[("hole_type", 1)], &[]);
    assert!(cbore.contains("counterbore Ø11 × 6.5") && cbore.contains("Screw head"), "{cbore}");
    let csink = with(&[("hole_type", 2), ("head", 3)], &[]);
    assert!(csink.contains("countersink Ø12.4 × 90°"), "{csink}");
    let tapped = with(&[("purpose", 1)], &[]);
    assert!(tapped.contains("Hole Ø5") && tapped.contains("thread M6 (pitch 1)") && tapped.contains("Automatic tap depth") && !tapped.contains("Fit"), "{tapped}");
    let ov = with(&[("hole_type", 1)], &[("override", true)]);
    assert!(ov.contains("Counterbore depth") && ov.contains("Counterbore Ø"), "{ov}");
    let thru = with(&[("end", 2)], &[]);
    assert!(!thru.contains("Drill point angle") && !thru.contains("Depth (full"), "{thru}");
    // M10 clearance close fit.
    let mut d = hole::dialog();
    let i = hole::size_names(ThreadStandard::MetricCoarse).iter().position(|n| n == "M10").unwrap();
    fields::set_choice(&mut d, "size", i);
    fields::set_choice(&mut d, "fit", 0);
    hole_refresh::refresh(&mut d);
    assert!(painted_text(&mut d).contains("Hole Ø10.5"));
}

#[test]
fn preselected_face_gives_a_centre_point_and_converts() {
    let s = demo_model::build();
    let st = &s.doc.studios[0];
    let state = s.result(st.id).unwrap().clone();
    let c = ConvCtx { state: &state, studio: st, editing: None };
    let body = state.bodies[0].id;
    let top = state.bodies[0].solid.faces.iter().find(|f| f.tag.role == Role::EndCap).unwrap().tag;
    let face = FaceRef { body, tag: top };
    let b = for_action(crate::input::Action::Hole, &[Selection::Face(face)], &c).unwrap();
    assert_eq!(b.refs["face"], vec![Selection::Face(face)]);
    assert_eq!(fields::text(&b.dialog, "face_points"), "0 mm, 0 mm");
    let FeatureKind::Hole(h) = to_kind(&b.dialog, &b.refs, &c).unwrap() else { panic!() };
    assert_eq!(h.locations.len(), 1);
    assert_eq!((h.size.as_str(), h.end), ("M6", HoleEnd::ThroughAll));
    // Adding a clicked point and round-tripping through the edit dialog.
    let mut d = b.dialog.clone();
    hole_refresh::push_point(&mut d, 12.5, -4.0);
    let k = to_kind(&d, &b.refs, &c).unwrap();
    let FeatureKind::Hole(h2) = &k else { panic!() };
    assert_eq!(h2.locations.len(), 2);
    let e = for_feature(&k, &c).unwrap();
    assert_eq!(to_kind(&e.dialog, &e.refs, &c).unwrap(), k);
    // Bad point text is reported.
    let mut bad = d.clone();
    if let Some(crate::ui::widgets::dialog::FieldKind::Text(t)) = bad.field_mut("face_points").map(|f| &mut f.kind) {
        *t = "1 mm".into();
    }
    assert!(to_kind(&bad, &b.refs, &c).is_err());
}
