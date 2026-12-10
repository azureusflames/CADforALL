//! Actions handled by the GUI itself (view, panes, files dialogs, settings…).
//! Everything else goes to the backend.

use super::{files, CadApp};
use crate::commands::{AppCommand, CameraCommand, DialogCommand, DocCommand, DocKind, FileCommand, FilePick, Notification, SelectionCommand, TreeCommand};
use crate::input::Action;
use crate::render::camera::StandardView;
use crate::scene::SceneRef;
use crate::settings::viewport::Projection;
use crate::ui::layout::{Layout, Pane};

impl CadApp {
    /// Returns true if handled here.
    pub(super) fn app_action(&mut self, ctx: &egui::Context, a: Action) -> bool {
        let s = &mut self.s;
        let view_cmd = |v| AppCommand::Camera(CameraCommand::SetView(v));
        match a {
            Action::ViewFront => s.push(view_cmd(StandardView::Front)),
            Action::ViewBack => s.push(view_cmd(StandardView::Back)),
            Action::ViewLeft => s.push(view_cmd(StandardView::Left)),
            Action::ViewRight => s.push(view_cmd(StandardView::Right)),
            Action::ViewTop => s.push(view_cmd(StandardView::Top)),
            Action::ViewBottom => s.push(view_cmd(StandardView::Bottom)),
            Action::ViewIso => s.push(view_cmd(StandardView::Iso)),
            Action::ZoomFit => s.push(AppCommand::Camera(CameraCommand::ZoomFit)),
            Action::ZoomIn => s.viewport.zoom_step(0.8),
            Action::ZoomOut => s.viewport.zoom_step(1.25),
            Action::NormalTo => self.normal_to_selection(),
            Action::ToggleProjection => {
                let v = &mut s.settings.viewport;
                v.projection = if v.projection == Projection::Perspective { Projection::Orthographic } else { Projection::Perspective };
                s.settings_dirty = true;
            }
            Action::ToggleGrid => toggle(&mut s.settings.viewport.show_grid, &mut s.settings_dirty),
            Action::TogglePlanes => toggle(&mut s.settings.viewport.show_planes, &mut s.settings_dirty),
            Action::ToggleEdges => toggle(&mut s.settings.viewport.show_edges, &mut s.settings_dirty),
            Action::ToggleFeatureTree => self.layout.toggle(Pane::FeatureTree),
            Action::ToggleProperties => self.layout.toggle(Pane::Properties),
            Action::ToggleErrorLog => self.layout.toggle(Pane::Log),
            Action::ToggleToolbar => self.layout.show_toolbar = !self.layout.show_toolbar,
            Action::ToggleStatusBar => self.layout.show_status_bar = !self.layout.show_status_bar,
            Action::ToggleDocTabs => self.layout.show_doc_tabs = !self.layout.show_doc_tabs,
            Action::ResetLayout => self.layout = Layout::default(),
            Action::SectionView => s.viewport.section.toggle(),
            Action::Settings => s.settings_window.open = true,
            Action::About => s.modals.about = true,
            Action::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Action::Open => {
                let pick = AppCommand::File(FileCommand::Pick(FilePick::Open));
                if s.backend.view().dirty {
                    s.push(AppCommand::Confirm { title: "Discard changes?".into(), message: "The document has unsaved changes. Open another document anyway?".into(), then: Box::new(pick) });
                } else {
                    s.push(pick);
                }
            }
            Action::SaveAs => s.push(AppCommand::File(FileCommand::Pick(FilePick::SaveAs))),
            Action::Import => s.push(AppCommand::File(FileCommand::Pick(FilePick::Import))),
            Action::Export => s.push(AppCommand::File(FileCommand::Pick(FilePick::Export))),
            Action::ToggleVariables => self.layout.toggle(Pane::Variables),
            Action::NewPartStudio => s.push(AppCommand::Document(DocCommand::New(DocKind::PartStudio))),
            Action::NewAssembly => s.push(AppCommand::Document(DocCommand::New(DocKind::Assembly))),
            Action::NewDrawing => s.push(AppCommand::Document(DocCommand::New(DocKind::Drawing))),
            Action::ClearSelection => s.push(AppCommand::Selection(SelectionCommand::Clear)),
            Action::SelectAll => self.select_all(),
            // in sketch mode Escape goes to the sketch editor (cancel tool / selection)
            Action::Escape if s.dialog.is_some() || !s.backend.view().sketch_mode => self.escape(),
            Action::Confirm if s.dialog.is_some() => s.push(AppCommand::Dialog(DialogCommand::Ok)),
            Action::Rename => {
                let tree = s.backend.view().tree.to_vec();
                if let Some(id) = s.tree_state.selected.first().copied() {
                    s.tree_state.start_rename(&tree, id);
                }
            }
            Action::Delete if !s.tree_state.selected.is_empty() => {
                let ids = std::mem::take(&mut s.tree_state.selected);
                s.queue.extend(ids.into_iter().map(|id| AppCommand::Tree(TreeCommand::Delete(id))));
            }
            _ => return false,
        }
        true
    }

    fn escape(&mut self) {
        let s = &mut self.s;
        if s.dialog.is_some() {
            s.push(AppCommand::Dialog(DialogCommand::Cancel));
        } else {
            s.highlights.selected.clear();
            s.tree_state.selected.clear();
        }
    }

    fn select_all(&mut self) {
        let scene = self.s.backend.view().scene;
        let all: Vec<SceneRef> = scene.bodies.iter().filter(|b| b.visible).map(|b| SceneRef::Body(b.id)).collect();
        self.s.push(AppCommand::Selection(SelectionCommand::Set(all)));
    }

    fn normal_to_selection(&mut self) {
        let scene = self.s.backend.view().scene;
        let dir = self.s.highlights.selected.iter().find_map(|r| match r {
            SceneRef::Plane(id) => scene.planes.iter().find(|p| p.id == *id).map(|p| (p.normal(), p.y_dir)),
            SceneRef::Face { body, face } => scene.body(*body).and_then(|b| {
                let t = b.face_triangles(*face).next()?;
                let [p0, p1, p2] = b.mesh.triangle(t);
                let n = (p1 - p0).cross(p2 - p0).normalize_or_zero();
                let up = if n.z.abs() > 0.9 { cad_core::DVec3::Y } else { cad_core::DVec3::Z };
                Some((n, up))
            }),
            _ => None,
        });
        match dir {
            Some((normal, up)) => self.s.push(AppCommand::Camera(CameraCommand::NormalTo { normal, up })),
            None => self.notify(Notification::info("Select a plane or planar face first")),
        }
    }
}

fn toggle(b: &mut bool, dirty: &mut bool) {
    *b = !*b;
    *dirty = true;
}

/// Show the native file dialog for `p` and queue the resulting command.
pub(super) fn pick(s: &mut super::state::AppState, p: FilePick) {
    let f = match p {
        FilePick::Open => files::open(),
        FilePick::SaveAs => files::save_as(),
        FilePick::Import => files::import(),
        FilePick::Export => files::export(),
    };
    if let Some(f) = f {
        s.push(AppCommand::File(f));
    }
}
