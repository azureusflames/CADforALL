//! Keeps the GUI-facing data (scene, tree, tabs) in sync with the session and
//! reports newly appearing feature errors as notifications.

use super::scene_build::{self, SceneInputs};
use super::ModelBackend;
use crate::backend::{BackendCtx, BackendEvent};
use crate::commands::Notification;
use cad_model::regen::RegenState;
use cad_model::FeatureId;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct SyncState {
    /// Session generation the GUI data was built from.
    pub generation: Option<u64>,
    /// Rebuild even if the generation did not change (visibility, dialogs…).
    pub force: bool,
    pub revision: u64,
    /// Errors already reported, per feature.
    pub errors_seen: BTreeMap<FeatureId, String>,
    /// Shown when the studio has no result yet.
    pub empty_state: RegenState,
}

impl ModelBackend {
    /// State the viewport shows and picks resolve against.
    pub(crate) fn base_state(&self) -> &RegenState {
        if let Some(l) = self.dialog.as_ref().and_then(|d| d.live.as_ref()) {
            return &l.base;
        }
        if let Some(s) = &self.sketch {
            return &s.live.base;
        }
        self.session.result(self.studio).unwrap_or(&self.sync.empty_state)
    }

    /// Rebuild everything the GUI shows.
    pub(crate) fn refresh(&mut self) {
        self.ensure_studio();
        self.rebuild_scene();
        self.rebuild_tree();
        self.rebuild_tabs();
        self.sync.generation = Some(self.session.generation);
        self.sync.force = false;
    }

    pub(crate) fn rebuild_scene(&mut self) {
        let live = self.dialog.as_ref().and_then(|d| d.live.as_ref());
        let (base, preview) = match (live, &self.sketch) {
            (Some(l), _) => (&l.base, self.session.result(self.studio)),
            (None, Some(s)) => (&s.live.base, None),
            (None, None) => (self.session.result(self.studio).unwrap_or(&self.sync.empty_state), None),
        };
        let Some(studio) = self.session.doc.studio(self.studio) else { return };
        let inp = SceneInputs {
            base,
            preview,
            studio,
            hidden: &self.hidden,
            editing_sketch: self.sketch.as_ref().map(|s| s.live.feature),
            show_regions: true,
        };
        let mut scene = scene_build::build(&inp, &mut self.cache);
        self.sync.revision = crate::scene::next_scene_revision();
        scene.revision = self.sync.revision;
        self.scene = scene;
        self.push_sketch_overlay();
    }

    /// After a command: rebuild if the model changed, report new errors.
    pub(crate) fn sync_after(&mut self, ctx: &mut BackendCtx) {
        if self.sync.generation != Some(self.session.generation) {
            self.reset_editor_baselines();
        }
        if self.sync.force || self.sync.generation != Some(self.session.generation) {
            self.refresh();
            self.update_asm_scene();
        }
        for n in self.new_errors() {
            ctx.events.push(BackendEvent::Notify(n));
        }
    }

    /// Errors that appeared since the last check (live-edited feature excluded).
    pub(crate) fn new_errors(&mut self) -> Vec<Notification> {
        let Some(res) = self.session.result(self.studio) else { return vec![] };
        let live = self.dialog.as_ref().and_then(|d| d.live.as_ref()).map(|l| l.feature).or(self.sketch.as_ref().map(|s| s.live.feature));
        let mut out = Vec::new();
        for (f, e) in &res.errors {
            if Some(*f) == live || self.sync.errors_seen.get(f) == Some(e) {
                continue;
            }
            let name = self.session.doc.studio(self.studio).and_then(|s| s.feature(*f)).map(|x| x.name.clone()).unwrap_or_default();
            out.push(Notification::error(format!("{name}: {e}")));
        }
        self.sync.errors_seen = res.errors.clone();
        out
    }

    /// Make sure `studio` / `active_tab` point at existing items.
    pub(crate) fn ensure_studio(&mut self) {
        let doc = &self.session.doc;
        if doc.studio(self.studio).is_none() {
            self.studio = doc.studios.first().map(|s| s.id).unwrap_or_default();
        }
        let exists = doc.studios.iter().any(|s| s.id.0 == self.active_tab)
            || doc.assemblies.iter().any(|a| a.id.0 == self.active_tab)
            || doc.drawings.iter().any(|d| d.id.0 == self.active_tab);
        if !exists {
            self.active_tab = self.studio.0;
        }
    }
}
