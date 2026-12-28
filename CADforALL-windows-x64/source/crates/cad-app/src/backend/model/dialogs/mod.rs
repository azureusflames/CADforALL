//! Declarative feature dialogs for every cad-model feature kind, with
//! conversion dialog → [`FeatureKind`] and prefill from an existing feature.
//!
//! Each dialog kind is described by a [`Spec`] (build / refresh visibility /
//! convert). Selection fields hold viewport picks; the backend keeps the
//! matching persistent model references in [`FieldRefs`].

mod body_ops;
mod datum;
mod edge_ops;
mod extrude;
mod face_edit;
mod fit;
pub mod fields;
mod gear;
mod gear_refresh;
mod hole;
pub mod hole_refresh;
mod pattern;
mod primitive;
mod revolve;
pub mod sketch;
pub mod standard_part;
mod sweep_loft;
mod thread;
mod text_profiles;

pub use fields::{ConvCtx, FieldRefs};

use crate::input::Action;
use crate::ui::widgets::dialog::FeatureDialog;
use cad_model::{FeatureKind, Selection};

/// A dialog plus its initial model references.
pub struct Built {
    pub dialog: FeatureDialog,
    pub refs: FieldRefs,
}

type BuildFn = fn(Option<&FeatureKind>, &[Selection], &ConvCtx) -> Built;
type ConvertFn = fn(&FeatureDialog, &FieldRefs, &ConvCtx) -> Result<FeatureKind, String>;

pub struct Spec {
    pub kind: &'static str,
    pub build: BuildFn,
    pub refresh: fn(&mut FeatureDialog),
    pub to_kind: ConvertFn,
}

fn no_refresh(_: &mut FeatureDialog) {}

const SPECS: &[Spec] = &[
    Spec { kind: "sketch", build: sketch::build, refresh: no_refresh, to_kind: sketch::to_kind },
    Spec { kind: "extrude", build: extrude::build, refresh: extrude::refresh, to_kind: extrude::to_kind },
    Spec { kind: "revolve", build: revolve::build, refresh: revolve::refresh, to_kind: revolve::to_kind },
    Spec { kind: "sweep", build: sweep_loft::build_sweep, refresh: sweep_loft::refresh_sweep, to_kind: sweep_loft::sweep_to_kind },
    Spec { kind: "loft", build: sweep_loft::build_loft, refresh: fields::refresh_targets, to_kind: sweep_loft::loft_to_kind },
    Spec { kind: "fillet", build: edge_ops::build_fillet, refresh: edge_ops::refresh_fillet, to_kind: edge_ops::fillet_to_kind },
    Spec { kind: "chamfer", build: edge_ops::build_chamfer, refresh: edge_ops::refresh_chamfer, to_kind: edge_ops::chamfer_to_kind },
    Spec { kind: "shell", build: edge_ops::build_shell, refresh: no_refresh, to_kind: edge_ops::shell_to_kind },
    Spec { kind: "boolean", build: body_ops::build_boolean, refresh: no_refresh, to_kind: body_ops::boolean_to_kind },
    Spec { kind: "linear_pattern", build: pattern::build_linear, refresh: pattern::refresh_linear, to_kind: pattern::linear_to_kind },
    Spec { kind: "circular_pattern", build: pattern::build_circular, refresh: pattern::refresh_circular, to_kind: pattern::circular_to_kind },
    Spec { kind: "mirror", build: body_ops::build_mirror, refresh: no_refresh, to_kind: body_ops::mirror_to_kind },
    Spec { kind: "transform", build: body_ops::build_transform, refresh: body_ops::refresh_transform, to_kind: body_ops::transform_to_kind },
    Spec { kind: "split", build: body_ops::build_split, refresh: no_refresh, to_kind: body_ops::split_to_kind },
    Spec { kind: "delete_bodies", build: body_ops::build_delete, refresh: no_refresh, to_kind: body_ops::delete_to_kind },
    Spec { kind: "plane", build: datum::build_plane, refresh: datum::refresh_plane, to_kind: datum::plane_to_kind },
    Spec { kind: "axis", build: datum::build_axis, refresh: datum::refresh_axis, to_kind: datum::axis_to_kind },
    Spec { kind: "primitive", build: primitive::build, refresh: primitive::refresh, to_kind: primitive::to_kind },
    Spec { kind: "gear", build: gear::build, refresh: gear_refresh::refresh, to_kind: gear::to_kind },
    Spec { kind: "thread", build: thread::build, refresh: thread::refresh, to_kind: thread::to_kind },
    Spec { kind: "hole", build: hole::build, refresh: hole_refresh::refresh, to_kind: hole::to_kind },
    Spec { kind: "standard_part", build: standard_part::build, refresh: standard_part::refresh, to_kind: standard_part::to_kind },
    Spec { kind: "fit", build: fit::build, refresh: fit::refresh, to_kind: fit::to_kind },
    Spec { kind: "offset_face", build: face_edit::build_offset, refresh: no_refresh, to_kind: face_edit::offset_to_kind },
    Spec { kind: "move_face", build: face_edit::build_move, refresh: face_edit::refresh_move, to_kind: face_edit::move_to_kind },
    Spec { kind: "delete_face", build: face_edit::build_delete, refresh: no_refresh, to_kind: face_edit::delete_to_kind },
    Spec { kind: "replace_face", build: face_edit::build_replace, refresh: no_refresh, to_kind: face_edit::replace_to_kind },
    Spec { kind: "draft", build: face_edit::build_draft, refresh: no_refresh, to_kind: face_edit::draft_to_kind },
];

pub fn spec(kind: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|s| s.kind == kind)
}

/// Dialog kind for an existing feature (None for sketches/imports: not dialog-edited).
pub fn kind_of(f: &FeatureKind) -> Option<&'static str> {
    Some(match f {
        FeatureKind::Sketch(_) | FeatureKind::Import(_) => return None,
        // edited from Tools → Analyze for printing
        FeatureKind::SplitForPrint(_) => return None,
        FeatureKind::Plane(_) => "plane",
        FeatureKind::Axis(_) => "axis",
        FeatureKind::Extrude(_) => "extrude",
        FeatureKind::Revolve(_) => "revolve",
        FeatureKind::Sweep(_) => "sweep",
        FeatureKind::Loft(_) => "loft",
        FeatureKind::Fillet(_) => "fillet",
        FeatureKind::Chamfer(_) => "chamfer",
        FeatureKind::Shell(_) => "shell",
        FeatureKind::Boolean(_) => "boolean",
        FeatureKind::LinearPattern(_) => "linear_pattern",
        FeatureKind::CircularPattern(_) => "circular_pattern",
        FeatureKind::Mirror(_) => "mirror",
        FeatureKind::Transform(_) => "transform",
        FeatureKind::Split(_) => "split",
        FeatureKind::DeleteBodies(_) => "delete_bodies",
        FeatureKind::Primitive(_) => "primitive",
        FeatureKind::Gear(_) => "gear",
        FeatureKind::Thread(_) => "thread",
        FeatureKind::Hole(_) => "hole",
        FeatureKind::StandardPart(_) => "standard_part",
        FeatureKind::Fit(_) => "fit",
        FeatureKind::FaceEdit(f) => face_edit::kind_of(&f.op),
    })
}

/// Dialog kind opened by a toolbar/menu action.
pub fn kind_for_action(a: Action) -> Option<&'static str> {
    Some(match a {
        Action::NewSketch => "sketch",
        Action::Extrude => "extrude",
        Action::Hole => "hole",
        Action::Revolve => "revolve",
        Action::Sweep => "sweep",
        Action::Loft => "loft",
        Action::Fillet => "fillet",
        Action::Chamfer => "chamfer",
        Action::Shell => "shell",
        Action::BooleanFeature => "boolean",
        Action::LinearPattern => "linear_pattern",
        Action::CircularPattern => "circular_pattern",
        Action::MirrorFeature => "mirror",
        Action::SplitPart => "split",
        Action::PlaneFeature => "plane",
        Action::AxisFeature => "axis",
        Action::TransformFeature => "transform",
        Action::DeleteBodies => "delete_bodies",
        Action::Primitive => "primitive",
        Action::Gear => "gear",
        Action::Thread => "thread",
        Action::Fit => "fit",
        Action::Draft => "draft",
        Action::OffsetFace => "offset_face",
        Action::MoveFace => "move_face",
        Action::DeleteFace => "delete_face",
        Action::ReplaceFace => "replace_face",
        _ => return None,
    })
}

/// Build the dialog for an action (new feature).
pub fn for_action(a: Action, pre: &[Selection], ctx: &ConvCtx) -> Option<Built> {
    let s = spec(kind_for_action(a)?)?;
    Some(finish(s, (s.build)(None, pre, ctx)))
}

/// Build a prefilled dialog for editing an existing feature.
pub fn for_feature(f: &FeatureKind, ctx: &ConvCtx) -> Option<Built> {
    let s = spec(kind_of(f)?)?;
    Some(finish(s, (s.build)(Some(f), &[], ctx)))
}

fn finish(s: &Spec, mut b: Built) -> Built {
    (s.refresh)(&mut b.dialog);
    b.dialog.sync_active_selection();
    b
}

/// Convert a dialog to a feature definition.
pub fn to_kind(d: &FeatureDialog, refs: &FieldRefs, ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let s = spec(&d.kind).ok_or_else(|| format!("unknown dialog '{}'", d.kind))?;
    (s.to_kind)(d, refs, ctx)
}

/// Model-aware refresh (e.g. the thread size list depends on the picked
/// face). Called after [`refresh`] whenever references are known.
pub fn refresh_with(d: &mut FeatureDialog, refs: &FieldRefs, ctx: &ConvCtx) {
    if d.kind == "thread" {
        thread::refresh_with(d, refs, ctx);
    }
    if d.kind == "fit" {
        fit::refresh_with(d, refs, ctx);
    }
}

/// Re-apply field visibility rules after a change.
pub fn refresh(d: &mut FeatureDialog) {
    if let Some(s) = spec(&d.kind) {
        (s.refresh)(d);
    }
    d.sync_active_selection();
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod ui_tests;
#[cfg(test)]
mod parts_ui_tests;
#[cfg(test)]
mod hole_tests;
