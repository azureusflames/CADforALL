//! Feature dialog sessions: open (new / edit), field changes with live
//! preview, OK (one undo step) and Cancel (restore).

use super::dialogs::{self, Built, ConvCtx, FieldRefs};
use super::live::{placeholder_kind, LiveEdit};
use super::refmap::RefMap;
use super::ModelBackend;
use crate::backend::{BackendCtx, BackendEvent};
use crate::commands::{DialogCommand, Notification};
use crate::input::Action;
use crate::scene::pick_result::SelectKind;
use crate::scene::SceneRef;
use crate::ui::widgets::dialog::{FeatureDialog, FieldKind, Variables};
use cad_model::{FeatureId, Selection};
use std::collections::HashMap;
use std::sync::Arc;

/// An open feature dialog and its model references.
pub struct DialogSession {
    /// None for dialogs that do not preview a feature (sketch plane, DXF import).
    pub live: Option<LiveEdit>,
    pub refs: FieldRefs,
    /// Viewport items per selection field, aligned 1:1 with `refs`.
    pub items: HashMap<String, Vec<SceneRef>>,
    /// File waiting for a DXF import dialog.
    pub dxf_path: Option<std::path::PathBuf>,
    /// Hole dialog: face clicked in the viewport and the hit point, applied
    /// on the next field change (see `hole_pick`).
    pub hole_click: Option<(SceneRef, cad_core::DVec3)>,
}

/// Does a model reference fit a selection field's filter?
pub fn fits(s: &Selection, filter: &[SelectKind]) -> bool {
    let k = match s {
        Selection::Region(_) => SelectKind::SketchRegion,
        Selection::Face(_) => SelectKind::Face,
        Selection::Edge(_) => SelectKind::Edge,
        Selection::Vertex { .. } => SelectKind::Vertex,
        Selection::Body(_) => SelectKind::Body,
        Selection::Plane(_) => SelectKind::Plane,
        Selection::Axis(_) | Selection::SketchEntity(_) => SelectKind::SketchEntity,
    };
    filter.contains(&k)
}

/// Align new viewport items with model refs: keep refs of unchanged items,
/// resolve new picks, drop picks that do not resolve or do not fit.
pub fn sync_refs(old_items: &[SceneRef], old_refs: &[Selection], new_items: &[SceneRef], filter: &[SelectKind], map: &RefMap) -> (Vec<SceneRef>, Vec<Selection>) {
    let mut used = vec![false; old_items.len()];
    let (mut items, mut refs) = (Vec::new(), Vec::new());
    for it in new_items {
        let kept = (0..old_items.len()).find(|j| !used[*j] && old_items[*j] == *it);
        let r = match kept {
            Some(j) => {
                used[j] = true;
                old_refs.get(j).copied()
            }
            None => map.to_model(it).filter(|s| fits(s, filter)),
        };
        if let Some(r) = r {
            items.push(*it);
            refs.push(r);
        }
    }
    (items, refs)
}

impl ModelBackend {
    pub(crate) fn variables_snapshot(&self) -> Arc<Variables> {
        let d = &self.session.doc;
        Arc::new(d.variables.evaluated_values(cad_expr::DocUnits::new(d.units.length, d.units.angle)))
    }

    pub(crate) fn doc_unit_settings(&self, fallback: &crate::settings::units::UnitSettings) -> crate::settings::units::UnitSettings {
        let u = &self.session.doc.units;
        crate::settings::units::UnitSettings { length: u.length, angle: u.angle, ..fallback.clone() }
    }

    /// Current viewport selection as model references.
    pub(crate) fn preselection(&self, sel: &[SceneRef]) -> Vec<Selection> {
        let map = RefMap::new(self.base_state(), &self.cache);
        sel.iter().filter_map(|r| map.to_model(r)).collect()
    }

    /// Open the dialog for a feature action.
    pub(crate) fn open_feature_dialog(&mut self, a: Action, ctx: &mut BackendCtx) {
        if self.editing_live() || self.dialog.is_some() {
            ctx.notify(Notification::info("Finish or cancel the current feature first"));
            return;
        }
        let pre = self.preselection(ctx.selection);
        if a == Action::NewSketch
            && let Some(p) = dialogs::fields::plane(&pre) {
                self.start_new_sketch(p, ctx);
                return;
            }
        let Some(studio) = self.session.doc.studio(self.studio) else { return };
        let conv = ConvCtx { state: self.session.result(self.studio).unwrap_or(&self.sync.empty_state), studio, editing: None };
        let Some(built) = dialogs::for_action(a, &pre, &conv) else { return };
        let live = if built.dialog.kind == "sketch" { None } else { LiveEdit::begin_new(&mut self.session, self.studio, placeholder_kind()) };
        self.start_dialog(built, live, None, ctx);
    }

    /// Open the prefilled dialog (or the sketch editor) for an existing feature.
    pub(crate) fn edit_feature(&mut self, f: FeatureId, ctx: &mut BackendCtx) {
        if self.editing_live() || self.dialog.is_some() {
            ctx.notify(Notification::info("Finish or cancel the current feature first"));
            return;
        }
        let Some(feat) = self.session.doc.studio(self.studio).and_then(|s| s.feature(f)).cloned() else { return };
        if matches!(feat.kind, cad_model::FeatureKind::Sketch(_)) {
            self.start_edit_sketch(f, ctx);
            return;
        }
        let Some(live) = LiveEdit::begin_edit(&mut self.session, self.studio, f) else { return };
        let Some(studio) = self.session.doc.studio(self.studio) else { return };
        let conv = ConvCtx { state: &live.base, studio, editing: Some(f) };
        let Some(built) = dialogs::for_feature(&feat.kind, &conv) else {
            live.cancel(&mut self.session);
            ctx.notify(Notification::info(format!("{} has no editable parameters", feat.name)));
            return;
        };
        self.start_dialog(built, Some(live), Some(f), ctx);
    }

    /// Show a dialog: map initial refs to viewport items, preview, open.
    pub(crate) fn start_dialog(&mut self, built: Built, live: Option<LiveEdit>, editing: Option<FeatureId>, ctx: &mut BackendCtx) {
        let Built { mut dialog, refs } = built;
        dialog.editing = editing.map(|f| f.0);
        dialog.variables = self.variables_snapshot();
        let doc_units = self.doc_unit_settings(ctx.units);
        dialog.reparse_quantities(&doc_units);
        self.dialog = Some(DialogSession { live, refs: FieldRefs::new(), items: HashMap::new(), dxf_path: None, hole_click: None });
        let map = RefMap::new(self.base_state(), &self.cache);
        let mut items = HashMap::new();
        let mut kept = FieldRefs::new();
        for (key, rs) in refs {
            let filter = selection_filter(&dialog, &key);
            let pairs: Vec<(SceneRef, Selection)> = rs.into_iter().filter(|r| fits(r, &filter)).filter_map(|r| map.to_scene(&r).map(|s| (s, r))).collect();
            set_items(&mut dialog, &key, pairs.iter().map(|p| p.0).collect());
            items.insert(key.clone(), pairs.iter().map(|p| p.0).collect());
            kept.insert(key, pairs.into_iter().map(|p| p.1).collect());
        }
        if let Some(ds) = &mut self.dialog {
            ds.refs = kept;
            ds.items = items;
        }
        dialogs::refresh(&mut dialog);
        dialog.reparse_quantities(&doc_units);
        self.refresh_with_model(&mut dialog);
        dialog.reparse_quantities(&doc_units);
        self.fill_labels(&mut dialog);
        dialog.error = self.apply_preview(&dialog);
        self.sync.force = true;
        ctx.events.push(BackendEvent::SetSelection(Vec::new()));
        ctx.events.push(BackendEvent::OpenDialog(dialog));
    }

    /// Model-aware dialog refresh (thread size list for the picked face).
    fn refresh_with_model(&self, d: &mut FeatureDialog) {
        let Some(ds) = self.dialog.as_ref() else { return };
        let Some(studio) = self.session.doc.studio(self.studio) else { return };
        let state = ds.live.as_ref().map(|l| &l.base).unwrap_or_else(|| self.base_state());
        let conv = ConvCtx { state, studio, editing: ds.live.as_ref().and_then(|l| (!l.is_new).then_some(l.feature)) };
        dialogs::refresh_with(d, &ds.refs, &conv);
    }

    /// Convert + preview; returns the error to show in the dialog.
    fn apply_preview(&mut self, d: &FeatureDialog) -> Option<String> {
        let ds = self.dialog.as_ref()?;
        let live = ds.live.as_ref()?;
        let studio = self.session.doc.studio(self.studio)?;
        let conv = ConvCtx { state: &live.base, studio, editing: (!live.is_new).then_some(live.feature) };
        let kind = dialogs::to_kind(d, &ds.refs, &conv);
        let (show, err) = match kind {
            Ok(k) => (d.preview.then_some(k), None),
            Err(e) => (None, Some(e)),
        };
        let had = show.is_some();
        live.update(&mut self.session, show);
        if had { live.error(&self.session) } else { err }
    }

    pub(crate) fn dialog_cmd(&mut self, c: &DialogCommand, ctx: &mut BackendCtx) {
        let Some(d) = ctx.dialog.cloned() else { return };
        match c {
            DialogCommand::FieldChanged { .. } | DialogCommand::PreviewToggled(_) => self.field_changed(d, ctx),
            DialogCommand::Ok => self.dialog_ok(d, ctx),
            DialogCommand::Cancel => self.dialog_cancel(ctx),
            DialogCommand::ActivateSelection { .. } => {}
        }
    }

    fn field_changed(&mut self, mut d: FeatureDialog, ctx: &mut BackendCtx) {
        if self.dialog.is_none() {
            return;
        }
        d.variables = self.variables_snapshot();
        let doc_units = self.doc_unit_settings(ctx.units);
        d.reparse_quantities(&doc_units);
        self.apply_hole_click(&mut d);
        self.sync_dialog_refs(&mut d);
        dialogs::refresh(&mut d);
        d.reparse_quantities(&doc_units);
        if d.kind == "sketch" {
            let refs = self.dialog.as_ref().map(|s| s.refs.clone()).unwrap_or_default();
            if let Some(p) = dialogs::fields::plane(dialogs::fields::refs(&refs, "plane")) {
                self.dialog = None;
                ctx.events.push(BackendEvent::CloseDialog);
                self.start_new_sketch(p, ctx);
                return;
            }
        }
        self.refresh_with_model(&mut d);
        d.reparse_quantities(&doc_units);
        self.fill_labels(&mut d);
        d.error = self.apply_preview(&d);
        self.sync.force = true;
        ctx.events.push(BackendEvent::ReplaceDialog(d));
    }

    /// Update `refs`/`items` from the dialog's selection fields.
    fn sync_dialog_refs(&mut self, d: &mut FeatureDialog) {
        let Some(ds) = self.dialog.as_mut() else { return };
        let base = match &ds.live {
            Some(l) => &l.base,
            None => self.session.result(self.studio).unwrap_or(&self.sync.empty_state),
        };
        let map = RefMap::new(base, &self.cache);
        for f in d.fields.iter_mut() {
            let FieldKind::Selection { filter, items, .. } = &mut f.kind else { continue };
            let old_items = ds.items.get(&f.key).cloned().unwrap_or_default();
            let old_refs = ds.refs.get(&f.key).cloned().unwrap_or_default();
            let (ni, nr) = sync_refs(&old_items, &old_refs, items, filter, &map);
            *items = ni.clone();
            ds.items.insert(f.key.clone(), ni);
            ds.refs.insert(f.key.clone(), nr);
        }
    }

    fn dialog_ok(&mut self, mut d: FeatureDialog, ctx: &mut BackendCtx) {
        self.sync_dialog_refs(&mut d);
        let Some(ds) = self.dialog.take() else { return };
        if d.kind == "import_dxf" {
            ctx.events.push(BackendEvent::CloseDialog);
            if let Some(p) = &ds.dxf_path {
                self.import_dxf(p, dialogs::sketch::dxf_plane(&ds.refs), ctx);
            }
            return;
        }
        let Some(live) = ds.live else {
            ctx.events.push(BackendEvent::CloseDialog);
            return;
        };
        let res = {
            let studio = self.session.doc.studio(self.studio);
            studio.map(|st| dialogs::to_kind(&d, &ds.refs, &ConvCtx { state: &live.base, studio: st, editing: (!live.is_new).then_some(live.feature) }))
        };
        match res {
            Some(Ok(kind)) => {
                live.commit(&mut self.session, kind);
                ctx.events.push(BackendEvent::CloseDialog);
            }
            Some(Err(e)) => {
                self.dialog = Some(DialogSession { live: Some(live), ..ds });
                ctx.events.push(BackendEvent::DialogError(Some(e)));
            }
            None => live.cancel(&mut self.session),
        }
        self.sync.force = true;
    }

    pub(crate) fn dialog_cancel(&mut self, ctx: &mut BackendCtx) {
        if let Some(ds) = self.dialog.take()
            && let Some(l) = ds.live {
                l.cancel(&mut self.session);
            }
        self.sync.force = true;
        ctx.events.push(BackendEvent::CloseDialog);
    }
}

impl ModelBackend {
    /// Human-readable name of a model reference.
    pub(crate) fn sel_label(&self, sel: &Selection) -> String {
        let st = self.session.doc.studio(self.studio);
        let feat = |f: FeatureId| st.and_then(|s| s.feature(f)).map(|x| x.name.clone()).unwrap_or_else(|| format!("feature {}", f.0));
        let body = |b: cad_model::BodyId| {
            let state = self.base_state();
            match (st, state.body(b)) {
                (Some(s), Some(x)) => super::scene_build::body_name_pub(s, x),
                _ => format!("part {}", b.0),
            }
        };
        match sel {
            Selection::Region(r) => format!("Region of {}", feat(r.sketch)),
            Selection::Face(f) => format!("Face of {}", body(f.body)),
            Selection::Edge(e) => format!("Edge of {}", body(e.body)),
            Selection::Vertex { point, .. } => format!("Vertex ({:.2}, {:.2}, {:.2})", point[0], point[1], point[2]),
            Selection::Body(b) => body(*b),
            Selection::Plane(p) => match p {
                cad_model::PlaneRef::Top => "Top plane".into(),
                cad_model::PlaneRef::Front => "Front plane".into(),
                cad_model::PlaneRef::Right => "Right plane".into(),
                cad_model::PlaneRef::Feature(f) => feat(*f),
                cad_model::PlaneRef::Face(f) => format!("Face of {}", body(f.body)),
            },
            Selection::Axis(cad_model::AxisRef::Feature(f)) => feat(*f),
            Selection::Axis(a) => format!("{a:?}"),
            Selection::SketchEntity(e) => format!("{} curve {}", feat(e.sketch), e.entity),
        }
    }

    /// Fill the dialog's item labels from the session's refs.
    pub(crate) fn fill_labels(&self, d: &mut FeatureDialog) {
        let Some(ds) = &self.dialog else { return };
        d.item_labels.clear();
        for (k, items) in &ds.items {
            for (it, r) in items.iter().zip(ds.refs.get(k).into_iter().flatten()) {
                d.item_labels.insert(*it, self.sel_label(r));
            }
        }
    }
}

fn selection_filter(d: &FeatureDialog, key: &str) -> Vec<SelectKind> {
    match d.field(key).map(|f| &f.kind) {
        Some(FieldKind::Selection { filter, .. }) => filter.clone(),
        _ => Vec::new(),
    }
}

fn set_items(d: &mut FeatureDialog, key: &str, v: Vec<SceneRef>) {
    if let Some(FieldKind::Selection { items, .. }) = d.field_mut(key).map(|f| &mut f.kind) {
        *items = v;
    }
}
