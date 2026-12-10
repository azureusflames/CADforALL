//! Gear / Thread buttons through the backend: immediate default gear,
//! thread dialog with a preselected cylindrical face, cosmetic overlays.

use super::refmap::RefMap;
use super::*;
use crate::backend::{BackendCtx, BackendEvent};
use crate::commands::DialogCommand;
use crate::input::Action;
use crate::scene::SceneRef;
use crate::settings::units::UnitSettings;
use crate::ui::widgets::dialog::{FeatureDialog, FieldKind};
use cad_model::feature::{BodyOp, PrimitiveFeature, PrimitiveShape};
use cad_model::{FaceRef, FeatureKind, PlaneRef, Selection};

fn run(b: &mut ModelBackend, cmd: AppCommand, sel: &[SceneRef], dialog: Option<&FeatureDialog>) -> Vec<BackendEvent> {
    let units = UnitSettings::default();
    let mut ctx = BackendCtx { selection: sel, units: &units, dialog, events: Vec::new() };
    b.handle(&cmd, &mut ctx);
    ctx.events
}

fn opened(ev: &[BackendEvent]) -> FeatureDialog {
    ev.iter().find_map(|e| if let BackendEvent::OpenDialog(d) = e { Some(d.clone()) } else { None }).expect("dialog opened")
}

fn replaced(ev: &[BackendEvent]) -> FeatureDialog {
    ev.iter().find_map(|e| if let BackendEvent::ReplaceDialog(d) = e { Some(d.clone()) } else { None }).expect("dialog replaced")
}

fn info(d: &FeatureDialog, key: &str) -> String {
    match &d.field(key).unwrap().kind {
        FieldKind::Info { text, .. } => text.clone(),
        _ => String::new(),
    }
}

#[test]
fn gear_button_shows_the_default_gear_immediately() {
    let mut b = ModelBackend::default();
    let d = opened(&run(&mut b, AppCommand::Action(Action::Gear), &[], None));
    assert_eq!(d.kind, "gear");
    assert!(d.error.is_none(), "{:?}", d.error);
    assert!(d.is_valid());
    assert!(b.scene.bodies.iter().any(|x| !x.pickable), "preview gear drawn");
    assert!(info(&d, "derived").contains("Pitch Ø 48.000"));
    // Switch to helical: still previews.
    let mut d2 = d.clone();
    crate::backend::model::dialogs::fields::set_choice(&mut d2, "type", 1);
    let d3 = replaced(&run(&mut b, AppCommand::Dialog(DialogCommand::FieldChanged { key: "type".into() }), &[], Some(&d2)));
    assert!(d3.error.is_none(), "{:?}", d3.error);
    run(&mut b, AppCommand::Dialog(DialogCommand::Ok), &[], Some(&d3));
    let f = b.session.doc.studios[0].features.last().unwrap();
    assert!(matches!(&f.kind, FeatureKind::Gear(g) if g.gear_type == cad_mech::GearType::Helical));
    assert_eq!(b.view().parts.len(), 1);
}

#[test]
fn thread_dialog_suggests_size_and_cosmetic_draws_overlays() {
    let mut s = cad_model::Session::default();
    let st = s.doc.studios[0].id;
    let prim = PrimitiveFeature { shape: PrimitiveShape::Cylinder { radius: "4 mm".into(), height: "20 mm".into() }, plane: PlaneRef::Top, op: BodyOp::default() };
    let id = s.add_feature(st, FeatureKind::Primitive(prim), None).unwrap();
    let mut b = ModelBackend::new(s);
    let _ = b.view();
    let face = FaceRef { body: cad_model::BodyId(id.0), tag: cad_core::FaceTag::new(id.0, cad_core::Role::Primitive, 0, 0) };
    let sref = RefMap::new(b.base_state(), &b.cache).to_scene(&Selection::Face(face)).expect("face in scene");
    let d = opened(&run(&mut b, AppCommand::Action(Action::Thread), &[sref], None));
    assert_eq!(d.kind, "thread");
    assert!(d.error.is_none(), "{:?}", d.error);
    assert!(info(&d, "info").contains("External M8"), "{}", info(&d, "info"));
    // Cosmetic: annotation overlays, unchanged volume.
    let mut d2 = d.clone();
    crate::backend::model::dialogs::fields::set_choice(&mut d2, "mode", 1);
    let d3 = replaced(&run(&mut b, AppCommand::Dialog(DialogCommand::FieldChanged { key: "mode".into() }), &[], Some(&d2)));
    assert!(d3.error.is_none(), "{:?}", d3.error);
    assert!(b.scene.sketches.iter().any(|o| o.id & super::scene_build::cosmetic_ns() == super::scene_build::cosmetic_ns()));
    run(&mut b, AppCommand::Dialog(DialogCommand::Ok), &[], Some(&d3));
    let f = b.session.doc.studios[0].features.last().unwrap();
    assert!(matches!(&f.kind, FeatureKind::Thread(t) if t.size == "M8"));
}
