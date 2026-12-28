//! Native documents: new / open / save as, autosave to the OS data dir.

use super::ModelBackend;
use crate::backend::{BackendCtx, BackendEvent};
use crate::commands::{FileCommand, Notification};
use cad_model::Session;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub struct FileState {
    pub last_autosave: Instant,
    /// Push the document units into the settings on the next frame (after new/open).
    pub units_from_doc: bool,
    /// Last units seen in the settings (to detect user changes).
    pub seen_units: Option<(cad_core::LengthUnit, cad_core::AngleUnit)>,
}

impl Default for FileState {
    fn default() -> Self {
        FileState { last_autosave: Instant::now(), units_from_doc: false, seen_units: None }
    }
}

/// `path` with the native extension.
pub fn with_native_ext(path: &Path) -> PathBuf {
    if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(cad_model::file::EXTENSION)) {
        path.to_path_buf()
    } else {
        let mut p = path.as_os_str().to_owned();
        p.push(".");
        p.push(cad_model::file::EXTENSION);
        PathBuf::from(p)
    }
}

/// Autosave file for a document name (no personal data: just the document name).
pub fn autosave_path(name: &str) -> Option<PathBuf> {
    let dir = directories::ProjectDirs::from("org", "CADforALL", "CADforALL")?.data_dir().join("autosave");
    let safe: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    Some(dir.join(format!("{}.{}", if safe.is_empty() { "Untitled".into() } else { safe }, cad_model::file::EXTENSION)))
}

impl ModelBackend {
    pub(crate) fn file_cmd(&mut self, f: &FileCommand, ctx: &mut BackendCtx) {
        match f {
            FileCommand::New => {
                let mut s = Session::default();
                if let Some((length, angle)) = self.files.seen_units {
                    s.doc.units = cad_model::document::DocumentUnits { length, angle };
                }
                s.history.max_depth = self.session.history.max_depth;
                self.replace_session(s, false);
                ctx.events.push(BackendEvent::CloseDialog);
                ctx.events.push(BackendEvent::ZoomFit);
            }
            FileCommand::Open(p) => self.open(p, ctx),
            FileCommand::SaveAs(p) => self.save_as(p, ctx),
            FileCommand::Import(p) => self.import(p, ctx),
            FileCommand::Export(p) => self.export(p, ctx),
            FileCommand::Pick(_) => {}
        }
    }

    pub(crate) fn open(&mut self, p: &Path, ctx: &mut BackendCtx) {
        match Session::open(p.to_path_buf()) {
            Ok(mut s) => {
                s.history.max_depth = self.session.history.max_depth;
                self.replace_session(s, true);
                ctx.events.push(BackendEvent::CloseDialog);
                ctx.events.push(BackendEvent::DocumentPath(p.to_path_buf()));
                ctx.events.push(BackendEvent::ZoomFit);
                ctx.notify(Notification::success(format!("Opened {}", p.display())));
            }
            Err(e) => ctx.notify(Notification::error(format!("Could not open {}: {e}", p.display()))),
        }
    }

    fn save_as(&mut self, p: &Path, ctx: &mut BackendCtx) {
        let p = with_native_ext(p);
        if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
            self.session.doc.name = stem.to_owned();
        }
        match self.session.save(Some(p.clone())) {
            Ok(()) => {
                ctx.events.push(BackendEvent::DocumentPath(p.clone()));
                ctx.notify(Notification::success(format!("Saved {}", p.display())));
            }
            Err(e) => ctx.notify(Notification::error(format!("Could not save {}: {e}", p.display()))),
        }
    }

    /// Write an autosave copy if the document changed and the interval elapsed.
    pub(crate) fn autosave_tick(&mut self, minutes: u32) -> Option<Notification> {
        if minutes == 0 || self.editing_live() || !self.session.is_dirty() {
            return None;
        }
        if self.files.last_autosave.elapsed().as_secs() < minutes as u64 * 60 {
            return None;
        }
        self.files.last_autosave = Instant::now();
        let path = autosave_path(&self.session.doc.name)?;
        let res = path.parent().map(std::fs::create_dir_all).transpose().map_err(|e| e.to_string()).and_then(|_| cad_model::file::save(&self.session.doc, &path).map_err(|e| e.to_string()));
        Some(match res {
            Ok(()) => Notification { toast: false, ..Notification::info(format!("Autosaved to {}", path.display())) },
            Err(e) => Notification::warn(format!("Autosave failed: {e}")),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_extension_and_autosave_name() {
        assert_eq!(with_native_ext(Path::new("/tmp/a")), PathBuf::from("/tmp/a.cadfa"));
        assert_eq!(with_native_ext(Path::new("/tmp/a.CADFA")), PathBuf::from("/tmp/a.CADFA"));
        assert_eq!(with_native_ext(Path::new("/tmp/a.v2")), PathBuf::from("/tmp/a.v2.cadfa"));
        if let Some(p) = autosave_path("My part/1") {
            assert!(p.ends_with("My_part_1.cadfa"));
        }
    }
}
