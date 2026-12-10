//! Per-frame work: settings ↔ document sync (undo depth, units) and autosave.

use super::ModelBackend;
use crate::backend::FrameCtx;
use crate::commands::AppCommand;
use cad_model::document::DocumentUnits;

impl ModelBackend {
    pub(crate) fn frame_tick(&mut self, f: &mut FrameCtx) {
        let g = &f.settings.general;
        self.session.history.max_depth = g.undo_depth.max(1) as usize;
        self.sync_units(f);
        // print-check settings live in the app settings
        if !self.print.loaded {
            self.print.settings = f.settings.print.clone();
            self.print.loaded = true;
        } else if self.print.dirty {
            f.settings.print = self.print.settings.clone();
            f.settings_changed = true;
            self.print.dirty = false;
        }
        crate::parts_ui::calibration::set(&f.settings.fits);
        let minutes = f.settings.general.autosave_minutes;
        if let Some(n) = self.autosave_tick(minutes) {
            f.queue.push(AppCommand::Notify(n));
        }
    }

    /// Document units follow the settings; a newly opened document pushes its
    /// units into the settings instead.
    fn sync_units(&mut self, f: &mut FrameCtx) {
        let u = &mut f.settings.units;
        let doc = &self.session.doc.units;
        if self.files.units_from_doc {
            self.files.units_from_doc = false;
            if (u.length, u.angle) != (doc.length, doc.angle) {
                u.length = doc.length;
                u.angle = doc.angle;
                f.settings_changed = true;
            }
            self.files.seen_units = Some((u.length, u.angle));
            return;
        }
        let now = (u.length, u.angle);
        if self.files.seen_units == Some(now) || self.editing_live() {
            return;
        }
        self.files.seen_units = Some(now);
        if (doc.length, doc.angle) != now {
            self.session.edit("Change units", |d| d.units = DocumentUnits { length: now.0, angle: now.1 });
            self.sync.force = true;
        }
    }
}
