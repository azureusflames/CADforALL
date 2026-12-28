//! Feature dialogs of the assembly editor (mate, transform, patterns):
//! open, live preview, accept, cancel.

pub mod mate;
pub mod pattern;
pub mod transform;

use super::library::PartLibrary;
use super::state::{ActiveDialog, DialogPurpose};
use super::types::AsmEvent;
use super::AssemblyEditor;
use crate::commands::DialogCommand;
use crate::ui::widgets::dialog::FeatureDialog;
use cad_assembly::Assembly;

/// Format a length (mm) as a dialog expression.
pub fn fmt_mm(v: f64) -> String {
    format!("{} mm", trim(v))
}

/// Format an angle (rad) as a dialog expression in degrees.
pub fn fmt_deg(v: f64) -> String {
    format!("{} deg", trim(v.to_degrees()))
}

fn trim(v: f64) -> String {
    let s = format!("{:.6}", if v.abs() < 5e-7 { 0.0 } else { v });
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Open a dialog; `base` is the state previews are applied to.
pub fn open(ed: &mut AssemblyEditor, dialog: FeatureDialog, purpose: DialogPurpose, snapshot: Assembly, base: Assembly) {
    ed.dialog = Some(ActiveDialog { dialog, purpose, snapshot, base, picks: Vec::new() });
}

/// Re-apply the dialog to `base` and store the result in `asm`.
pub fn preview(ed: &mut AssemblyEditor, asm: &mut Assembly, parts: &PartLibrary) -> Result<(), String> {
    let units = ed.units.clone();
    let Some(d) = ed.dialog.as_mut() else { return Ok(()) };
    update_visibility(d, &units);
    let mut work = d.base.clone();
    let res = if d.dialog.preview || matches!(d.purpose, DialogPurpose::Mate { .. }) { apply(d, &mut work, parts) } else { Ok(()) };
    d.dialog.error = res.as_ref().err().cloned();
    *asm = work;
    res
}

fn update_visibility(d: &mut ActiveDialog, units: &crate::settings::units::UnitSettings) {
    match d.purpose {
        DialogPurpose::Mate { .. } => mate::update_visibility(&mut d.dialog, units),
        DialogPurpose::LinearPattern { .. } | DialogPurpose::CircularPattern { .. } => pattern::update_visibility(&mut d.dialog),
        DialogPurpose::Transform { .. } => {}
    }
}

fn apply(d: &ActiveDialog, asm: &mut Assembly, parts: &PartLibrary) -> Result<(), String> {
    match &d.purpose {
        DialogPurpose::Mate { mate, .. } => mate::apply(&d.dialog, *mate, asm),
        DialogPurpose::Transform { instances } => transform::apply(&d.dialog, instances, asm),
        DialogPurpose::LinearPattern { seeds } => pattern::apply_linear(&d.dialog, &d.picks, seeds, asm, parts).map(|_| ()),
        DialogPurpose::CircularPattern { seeds } => pattern::apply_circular(&d.dialog, &d.picks, seeds, asm, parts).map(|_| ()),
    }
}

/// Accept: final apply, close, report a change.
pub fn accept(ed: &mut AssemblyEditor, asm: &mut Assembly, parts: &PartLibrary) -> Vec<AsmEvent> {
    let Some(mut d) = ed.dialog.take() else { return Vec::new() };
    d.dialog.preview = true;
    let mut work = d.base.clone();
    if let Err(e) = apply(&d, &mut work, parts) {
        d.dialog.error = Some(e.clone());
        ed.dialog = Some(d);
        return vec![AsmEvent::Status(e)];
    }
    *asm = work;
    ed.analysis.key = 0;
    let what = match &d.purpose {
        DialogPurpose::Mate { new: true, .. } => "Mate added",
        DialogPurpose::Mate { .. } => "Mate updated",
        DialogPurpose::Transform { .. } => "Instances transformed",
        DialogPurpose::LinearPattern { .. } | DialogPurpose::CircularPattern { .. } => "Pattern created",
    };
    vec![AsmEvent::Changed, AsmEvent::Status(what.into())]
}

/// Cancel: restore the snapshot.
pub fn cancel(ed: &mut AssemblyEditor, asm: &mut Assembly) -> Vec<AsmEvent> {
    if let Some(d) = ed.dialog.take() {
        *asm = d.snapshot;
        return vec![AsmEvent::Status("Cancelled".into())];
    }
    Vec::new()
}

/// Route dialog widget output.
pub fn handle_commands(ed: &mut AssemblyEditor, cmds: Vec<DialogCommand>, asm: &mut Assembly, parts: &PartLibrary) -> Vec<AsmEvent> {
    let mut out = Vec::new();
    for c in cmds {
        match c {
            DialogCommand::FieldChanged { .. } | DialogCommand::PreviewToggled(_) => {
                if let Err(e) = preview(ed, asm, parts) {
                    out.push(AsmEvent::Status(e));
                }
            }
            DialogCommand::Ok => out.extend(accept(ed, asm, parts)),
            DialogCommand::Cancel => out.extend(cancel(ed, asm)),
            DialogCommand::ActivateSelection { .. } => {}
        }
    }
    out
}

/// Route a viewport click into the dialog's active selection field.
pub fn offer_pick(ed: &mut AssemblyEditor, pick: &crate::scene::PickResult, asm: &mut Assembly, parts: &PartLibrary) -> bool {
    let Some(d) = ed.dialog.as_mut() else { return false };
    if !d.dialog.offer_pick(pick.target) {
        return false;
    }
    d.picks.retain(|p| p.target != pick.target);
    if d.dialog.all_selected().contains(&pick.target) {
        d.picks.push(*pick);
    }
    let _ = preview(ed, asm, parts);
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn formatting() {
        assert_eq!(super::fmt_mm(2.5), "2.5 mm");
        assert_eq!(super::fmt_mm(-0.0000001), "0 mm");
        assert_eq!(super::fmt_deg(std::f64::consts::FRAC_PI_2), "90 deg");
    }
}
