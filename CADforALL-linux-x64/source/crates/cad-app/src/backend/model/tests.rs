//! Integration tests of the model backend through the `Backend` trait.

use super::*;
use crate::backend::{BackendCtx, BackendEvent};
use crate::commands::{DialogCommand, TreeCommand};
use crate::input::Action;
use crate::scene::SceneRef;
use crate::settings::units::UnitSettings;

fn run(b: &mut ModelBackend, cmd: AppCommand, sel: &[SceneRef], dialog: Option<&crate::ui::widgets::dialog::FeatureDialog>) -> Vec<BackendEvent> {
    let units = UnitSettings::default();
    let mut ctx = BackendCtx { selection: sel, units: &units, dialog, events: Vec::new() };
    b.handle(&cmd, &mut ctx);
    ctx.events
}

fn opened(ev: &[BackendEvent]) -> crate::ui::widgets::dialog::FeatureDialog {
    ev.iter().find_map(|e| if let BackendEvent::OpenDialog(d) = e { Some(d.clone()) } else { None }).expect("dialog opened")
}

#[test]
fn demo_backend_view() {
    let b = ModelBackend::with_demo_model();
    let v = b.view();
    assert_eq!(v.tree.len(), ids::FIXED_COUNT + 5);
    assert_eq!(v.parts.len(), 1);
    assert_eq!(v.rollback, v.tree.len());
    assert!(v.scene.bodies.iter().any(|x| x.id < ids::PART_TREE));
    assert!(!v.dirty);
    assert_eq!(v.tabs.len(), 1);
}

#[test]
fn feature_dialog_preview_ok_and_cancel() {
    let mut b = ModelBackend::with_demo_model();
    let n = b.session.doc.studios[0].features.len();
    let ev = run(&mut b, AppCommand::Action(Action::Primitive), &[], None);
    let d = opened(&ev);
    // preview: a temporary feature exists, no undo step
    assert_eq!(b.session.doc.studios[0].features.len(), n + 1);
    assert!(!b.session.history.can_undo());
    assert!(b.scene.bodies.iter().any(|x| !x.pickable), "preview body drawn");
    run(&mut b, AppCommand::Dialog(DialogCommand::Ok), &[], Some(&d));
    assert_eq!(b.session.doc.studios[0].features.len(), n + 1);
    assert!(b.session.history.can_undo());
    assert_eq!(b.view().parts.len(), 2);
    // cancel restores
    let ev = run(&mut b, AppCommand::Action(Action::Primitive), &[], None);
    let d = opened(&ev);
    run(&mut b, AppCommand::Dialog(DialogCommand::Cancel), &[], Some(&d));
    assert_eq!(b.session.doc.studios[0].features.len(), n + 1);
    run(&mut b, AppCommand::Action(Action::Undo), &[], None);
    assert_eq!(b.session.doc.studios[0].features.len(), n);
}

#[test]
fn edit_existing_feature_with_variable_expression() {
    let mut b = ModelBackend::with_demo_model();
    let ext = b.session.doc.studios[0].features[1].id;
    let ev = run(&mut b, AppCommand::Tree(TreeCommand::Edit(ext.0)), &[], None);
    let mut d = opened(&ev);
    assert_eq!(d.editing, Some(ext.0));
    if let Some(crate::ui::widgets::dialog::FieldKind::Quantity { expr, value, .. }) = d.field_mut("depth").map(|f| &mut f.kind) {
        *expr = "#width / 2".into();
        *value = Ok(30.0);
    }
    let ev = run(&mut b, AppCommand::Dialog(DialogCommand::FieldChanged { key: "depth".into() }), &[], Some(&d));
    assert!(ev.iter().any(|e| matches!(e, BackendEvent::ReplaceDialog(x) if x.error.is_none())), "{ev:?}");
    run(&mut b, AppCommand::Dialog(DialogCommand::Ok), &[], Some(&d));
    let f = &b.session.doc.studios[0].features[1];
    assert!(matches!(&f.kind, cad_model::FeatureKind::Extrude(e) if matches!(&e.end, cad_model::feature::EndCondition::Blind(x) if x.as_str() == "#width / 2")));
    let st = b.studio;
    let res = b.session.result(st).unwrap();
    assert!(res.errors.is_empty(), "{:?}", res.errors);
}

#[test]
fn delete_with_dependents_asks() {
    let mut b = ModelBackend::with_demo_model();
    let sk = b.session.doc.studios[0].features[0].id;
    let ev = run(&mut b, AppCommand::Tree(TreeCommand::Delete(sk.0)), &[], None);
    assert!(ev.iter().any(|e| matches!(e, BackendEvent::Command(AppCommand::Confirm { .. }))));
    run(&mut b, AppCommand::Tree(TreeCommand::DeleteForce(sk.0)), &[], None);
    assert!(b.session.doc.studios[0].features.is_empty());
}

#[test]
fn sketch_session_is_one_undo_step() {
    let mut b = ModelBackend::default();
    let ev = run(&mut b, AppCommand::Action(Action::NewSketch), &[SceneRef::Plane(ids::PLANE_TOP)], None);
    assert!(ev.iter().any(|e| matches!(e, BackendEvent::LookAt { .. })));
    assert!(b.view().sketch_mode);
    if let Some(s) = b.sketch.as_mut() {
        let mut sk = s.editor.sketch().clone();
        cad_sketch::ops::rectangle(&mut sk, cad_core::DVec2::ZERO, cad_core::DVec2::new(10.0, 5.0));
        s.editor.replace_sketch(sk);
    }
    run(&mut b, AppCommand::Action(Action::FinishSketch), &[], None);
    assert!(!b.view().sketch_mode);
    let st = b.studio;
    let f = b.session.doc.studios[0].features[0].id;
    assert_eq!(b.session.result(st).unwrap().sketches[&f].regions.len(), 1);
    assert!(b.session.history.can_undo());
    b.session.undo();
    assert!(b.session.doc.studios[0].features.is_empty());
}

#[test]
fn tabs_and_visibility() {
    let mut b = ModelBackend::with_demo_model();
    run(&mut b, AppCommand::Document(crate::commands::DocCommand::New(crate::commands::DocKind::Assembly)), &[], None);
    assert_eq!(b.view().tabs.len(), 2);
    let part = b.parts[0].id;
    run(&mut b, AppCommand::Tree(TreeCommand::ToggleVisibility(part)), &[], None);
    assert_eq!(b.parts[0].visible, Some(false));
}

#[test]
fn assembly_tab_hosts_editor_and_part_library() {
    let mut b = ModelBackend::with_demo_model();
    run(&mut b, AppCommand::Document(crate::commands::DocCommand::New(crate::commands::DocKind::Assembly)), &[], None);
    assert_eq!(b.active_kind(), crate::commands::DocKind::Assembly);
    let lib = b.part_library();
    assert_eq!(lib.parts.len(), 1);
    assert!(lib.parts[0].mass.is_some());
    // actions on the assembly tab go to the assembly editor; features are refused
    let ev = run(&mut b, AppCommand::Action(Action::Extrude), &[], None);
    assert!(ev.iter().any(|e| matches!(e, BackendEvent::Notify(_))));
    assert!(b.dialog.is_none());
    run(&mut b, AppCommand::Document(crate::commands::DocCommand::New(crate::commands::DocKind::Drawing)), &[], None);
    assert_eq!(b.active_kind(), crate::commands::DocKind::Drawing);
    assert_eq!(b.view().tabs.len(), 3);
}

#[test]
fn scene_revisions_are_disjoint_and_three_point_plane_and_var_gear_roundtrip() {
    let mut b = ModelBackend::with_demo_model();
    let studio_rev = b.view().scene.revision;
    run(&mut b, AppCommand::Document(crate::commands::DocCommand::New(crate::commands::DocKind::Assembly)), &[], None);
    b.update_asm_scene();
    let asm_rev = b.view().scene.revision;
    assert_ne!(studio_rev, asm_rev);

    // Switch back to Part Studio 1, define `#mod_val = 2 mm`, add a 3-point plane and a `#mod_val` gear, then edit both.
    let st_id = b.studio;
    run(&mut b, AppCommand::Document(crate::commands::DocCommand::Activate(st_id.0)), &[], None);
    b.session.set_variable("mod_val", "2 mm").unwrap();
    let plane_feat = b
        .session
        .add_feature(
            st_id,
            cad_model::FeatureKind::Plane(cad_model::feature::PlaneFeature {
                def: cad_model::feature::PlaneDef::ThreePoints {
                    points: [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 5.0]],
                },
                flip: false,
            }),
            Some("3pt".into()),
        )
        .unwrap();
    let g = cad_model::feature::GearFeature {
        size: cad_model::feature::GearSize::Module(cad_model::Expr::new("#mod_val")),
        ..Default::default()
    };
    let gear_feat = b.session.add_feature(st_id, cad_model::FeatureKind::Gear(Box::new(g)), Some("GearVar".into())).unwrap();
    b.refresh();

    // Edit 3-point plane and immediately confirm OK -> all 3 stored points must survive.
    let ev = run(&mut b, AppCommand::Tree(TreeCommand::Edit(plane_feat.0)), &[], None);
    let dlg = ev.into_iter().find_map(|e| if let BackendEvent::OpenDialog(d) = e { Some(d) } else { None }).unwrap();
    assert_eq!(dlg.selection_items("points").len(), 3);
    let ev2 = run(&mut b, AppCommand::Dialog(crate::commands::DialogCommand::Ok), &[], Some(&dlg));
    assert!(ev2.contains(&BackendEvent::CloseDialog));

    // Edit `#mod_val` gear -> `#mod_val` parses against document variables (`is_valid() == true`) and OK succeeds.
    let ev3 = run(&mut b, AppCommand::Tree(TreeCommand::Edit(gear_feat.0)), &[], None);
    let gdlg = ev3.into_iter().find_map(|e| if let BackendEvent::OpenDialog(d) = e { Some(d) } else { None }).unwrap();
    assert!(gdlg.is_valid(), "gear dialog with #mod_val should be valid: {:?}", gdlg.field("module"));
    let ev4 = run(&mut b, AppCommand::Dialog(crate::commands::DialogCommand::Ok), &[], Some(&gdlg));
    assert!(ev4.contains(&BackendEvent::CloseDialog));
}
