//! Hosts the assembly and drawing tab editors (`assembly_ui`, `drawing_ui`).
//!
//! Editors work on a copy of the tab's data which is written back to the
//! document directly (no undo step); on `Changed` the change since the last
//! baseline is recorded as one undo step through `Session::edit`.

use super::ModelBackend;
use crate::assembly_ui::{self, AsmCtx, AsmDrag, AsmEvent, AsmViewportInput, AssemblyEditor, DragPhase, PartEntry, PartLibrary};
use crate::backend::{BackendCtx, BackendEvent, SolverStatus, UiCtx, ViewportPointer};
use crate::commands::{DocKind, Notification, TreeCommand};
use crate::drawing_ui::{self, DrawingEditor, DrawingEvent, DrawingExportFormat};
use crate::input::Action;
use crate::scene::{PickResult, RenderScene};
use crate::theme::Theme;
use crate::ui::widgets::tree::{view as tree_view, TreeState};
use cad_assembly::util::MassProperties;
use cad_assembly::Assembly;
use cad_core::DVec3;
use cad_drawing::{Drawing, SourceBody};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Default)]
pub struct TabEditors {
    asm: HashMap<u64, AssemblyEditor>,
    drw: HashMap<u64, DrawingEditor>,
    asm_base: HashMap<u64, Assembly>,
    drw_base: HashMap<u64, Drawing>,
    pub asm_scene: RenderScene,
    tree_state: TreeState,
    library: Option<(u64, Arc<PartLibrary>)>,
    sources: HashMap<u64, (u64, Arc<Vec<SourceBody>>)>,
    drag: DragTracker,
    style: Option<(Theme, crate::settings::units::UnitSettings)>,
}

impl TabEditors {
    pub(crate) fn asm_has_dialog(&self, id: u64) -> bool {
        self.asm.get(&id).is_some_and(|ed| ed.dialog.is_some())
    }
}

/// Turns pointer state into assembly drag phases.
#[derive(Default)]
struct DragTracker {
    press: Option<((DVec3, DVec3), Option<PickResult>)>,
    dragging: bool,
}

impl DragTracker {
    fn update(&mut self, p: &ViewportPointer) -> Option<AsmDrag> {
        if p.primary_pressed {
            self.press = p.ray.map(|r| (r, p.hovered));
            self.dragging = false;
        }
        let start = self.press.and_then(|x| x.1);
        if self.dragging && (p.primary_released || !p.primary_down) {
            self.dragging = false;
            self.press = None;
            return Some(AsmDrag { phase: DragPhase::End, start });
        }
        if !p.primary_down {
            self.press = None;
            return None;
        }
        let (Some(((o0, d0), _)), Some((o, d))) = (self.press, p.ray) else { return None };
        if self.dragging {
            return Some(AsmDrag { phase: DragPhase::Move, start });
        }
        if (d - d0).length() > 0.004 || (o - o0).length() > 4.0 * p.world_per_point {
            self.dragging = true;
            return Some(AsmDrag { phase: DragPhase::Start, start });
        }
        None
    }
}

impl ModelBackend {
    /// Bodies of every part studio as an assembly part library (cached per generation).
    pub(crate) fn part_library(&mut self) -> Arc<PartLibrary> {
        let generation = self.session.generation;
        if let Some((g, l)) = &self.editors.library
            && *g == generation {
                return l.clone();
            }
        let mut parts = Vec::new();
        for st in &self.session.doc.studios {
            let Some(res) = self.session.result(st.id) else { continue };
            for b in &res.bodies {
                let mp = cad_kernel::mass_properties(&b.solid, st.body_props.iter().find(|p| p.body == b.id).and_then(|p| p.density).unwrap_or(1.0));
                parts.push(PartEntry {
                    part_ref: assembly_ui::make_part_ref(st.id.0, b.id.0),
                    name: format!("{} / {}", st.name, super::scene_build::body_name_pub(st, b)),
                    mesh: cad_kernel::tessellate(&b.solid),
                    mass: Some(MassProperties { mass: mp.mass, volume: mp.volume, center_of_mass: mp.centroid, inertia: mp.inertia }),
                    revision: Arc::as_ptr(&b.solid) as usize as u64,
                });
            }
        }
        let l = Arc::new(PartLibrary::new(parts));
        self.editors.library = Some((generation, l.clone()));
        l
    }

    /// Bodies of a drawing's source studio.
    fn drawing_sources(&mut self, drawing: u64) -> Arc<Vec<SourceBody>> {
        let generation = self.session.generation;
        if let Some((g, s)) = self.editors.sources.get(&drawing)
            && *g == generation {
                return s.clone();
            }
        let src = self.session.doc.drawings.iter().find(|d| d.id.0 == drawing).map(|d| d.source);
        let bodies: Vec<SourceBody> = src.and_then(|s| self.session.result(s)).map(|r| r.bodies.iter().filter_map(|b| r.drawing_source(b.id)).collect()).unwrap_or_default();
        let s = Arc::new(bodies);
        self.editors.sources.insert(drawing, (generation, s.clone()));
        s
    }

    /// Forget baselines (after undo / redo / regeneration).
    pub(crate) fn reset_editor_baselines(&mut self) {
        self.editors.asm_base.clear();
        self.editors.drw_base.clear();
    }

    /// Run `f` on the active assembly (working copy), store the result, and
    /// record an undo step when it reports `Changed`.
    fn with_assembly<R>(&mut self, f: impl FnOnce(&mut AssemblyEditor, &mut Assembly, &PartLibrary) -> (R, Vec<AsmEvent>)) -> Option<(R, Vec<AsmEvent>)> {
        let id = self.active_tab;
        let lib = self.part_library();
        let idx = self.session.doc.assemblies.iter().position(|a| a.id.0 == id)?;
        let mut work = self.session.doc.assemblies[idx].assembly.clone();
        let base = self.editors.asm_base.entry(id).or_insert_with(|| work.clone()).clone();
        let ed = self.editors.asm.entry(id).or_default();
        if let Some((t, u)) = &self.editors.style {
            ed.set_style(t, u);
        }
        let (r, ev) = f(ed, &mut work, &lib);
        commit_tab_edit(
            &mut self.session,
            &mut self.editors.asm_base,
            id,
            "Edit assembly",
            ev.contains(&AsmEvent::Changed),
            work,
            base,
            |doc, val| {
                if let Some(a) = doc.assemblies.iter_mut().find(|a| a.id.0 == id) {
                    a.assembly = val;
                }
            },
        );
        Some((r, ev))
    }

    fn with_drawing<R>(&mut self, f: impl FnOnce(&mut DrawingEditor, &mut Drawing, &[SourceBody]) -> (R, Vec<DrawingEvent>)) -> Option<(R, Vec<DrawingEvent>)> {
        let id = self.active_tab;
        let sources = self.drawing_sources(id);
        let callouts = self.drawing_hole_callouts(id);
        let idx = self.session.doc.drawings.iter().position(|d| d.id.0 == id)?;
        let mut work = self.session.doc.drawings[idx].drawing.clone();
        let base = self.editors.drw_base.entry(id).or_insert_with(|| work.clone()).clone();
        let ed = self.editors.drw.entry(id).or_default();
        ed.hole_callouts = callouts;
        let (r, ev) = f(ed, &mut work, &sources);
        commit_tab_edit(
            &mut self.session,
            &mut self.editors.drw_base,
            id,
            "Edit drawing",
            ev.contains(&DrawingEvent::Changed),
            work,
            base,
            |doc, val| {
                if let Some(d) = doc.drawings.iter_mut().find(|d| d.id.0 == id) {
                    d.drawing = val;
                }
            },
        );
        Some((r, ev))
    }

    fn asm_events(&mut self, ev: Vec<AsmEvent>, out: &mut Vec<BackendEvent>) {
        for e in ev {
            match e {
                AsmEvent::Status(t) => self.solver = SolverStatus::Text(t),
                AsmEvent::Notify(t) => out.push(BackendEvent::Notify(Notification::info(t))),
                AsmEvent::ZoomFit => out.push(BackendEvent::ZoomFit),
                AsmEvent::Changed => {}
            }
        }
        self.update_asm_scene();
        if self.active_kind() == DocKind::Assembly
            && let Some(ed) = self.editors.asm.get(&self.active_tab) {
                out.push(BackendEvent::SetSelection(ed.highlights().selected));
            }
    }

    fn drawing_events(&mut self, ev: Vec<DrawingEvent>, out: &mut Vec<BackendEvent>) {
        for e in ev {
            match e {
                DrawingEvent::Status(t) => self.solver = SolverStatus::Text(t),
                DrawingEvent::Export(fmt) => {
                    if let Some(n) = self.export_drawing(fmt) {
                        out.push(BackendEvent::Notify(n));
                    }
                }
                DrawingEvent::Changed => {}
            }
        }
    }

    fn export_drawing(&mut self, fmt: DrawingExportFormat) -> Option<Notification> {
        let id = self.active_tab;
        let item = self.session.doc.drawings.iter().find(|d| d.id.0 == id)?.clone();
        let ext = match fmt {
            DrawingExportFormat::Svg => "svg",
            DrawingExportFormat::Dxf => "dxf",
            DrawingExportFormat::Pdf => "pdf",
        };
        let path = rfd::FileDialog::new().add_filter(ext.to_uppercase(), &[ext]).set_file_name(format!("{}.{ext}", item.name)).save_file()?;
        let sources = self.drawing_sources(id);
        Some(match drawing_ui::export_bytes(&item.drawing, &sources, fmt).and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string())) {
            Ok(()) => Notification::success(format!("Exported drawing to {}", path.display())),
            Err(e) => Notification::error(format!("Drawing export failed: {e}")),
        })
    }

    /// Rebuild the assembly scene shown in the 3D viewport.
    pub(crate) fn update_asm_scene(&mut self) {
        if self.active_kind() != DocKind::Assembly {
            return;
        }
        let id = self.active_tab;
        let lib = self.part_library();
        let Some(item) = self.session.doc.assemblies.iter().find(|a| a.id.0 == id) else { return };
        let ed = self.editors.asm.entry(id).or_default();
        self.editors.asm_scene = ed.scene(&item.assembly, &lib);
    }

    pub(crate) fn editors_set_style(&mut self, t: &Theme, u: &crate::settings::units::UnitSettings) {
        if self.editors.style.as_ref().is_none_or(|(a, b)| a != t || b != u) {
            self.editors.style = Some((t.clone(), u.clone()));
        }
    }

    /// Actions on assembly / drawing tabs. `None` = not handled here.
    pub(crate) fn editor_action(&mut self, a: Action, ctx: &mut BackendCtx) -> Option<bool> {
        match self.active_kind() {
            DocKind::PartStudio => None,
            DocKind::Assembly => {
                let (handled, ev) = self.with_assembly(|ed, asm, lib| {
                    let mut c = AsmCtx::new();
                    let h = ed.handle_action(a, asm, lib, &mut c);
                    (h, c.events)
                })?;
                self.asm_events(ev, &mut ctx.events);
                handled.then_some(true)
            }
            DocKind::Drawing => {
                let (handled, ev) = self.with_drawing(|ed, d, _| {
                    let mut ev = Vec::new();
                    let h = ed.handle_action(a, d, &mut ev);
                    (h, ev)
                })?;
                self.drawing_events(ev, &mut ctx.events);
                handled.then_some(true)
            }
        }
    }

    /// Viewport pointer on an assembly tab.
    pub(crate) fn assembly_viewport(&mut self, p: &ViewportPointer, ctx: &mut BackendCtx) -> bool {
        if self.active_kind() != DocKind::Assembly {
            return false;
        }
        let drag = self.editors.drag.update(p);
        let input = AsmViewportInput {
            hover: p.hovered,
            click: (p.clicked && drag.is_none()).then_some(p.hovered),
            drag,
            cursor_ray: p.ray,
            view_dir: p.ray.map(|r| r.1).unwrap_or(DVec3::NEG_Z),
            modifiers: p.modifiers,
        };
        if let Some(((), ev)) = self.with_assembly(|ed, asm, lib| ((), ed.handle_viewport(&input, asm, lib))) {
            self.asm_events(ev, &mut ctx.events);
        }
        true
    }

    /// Feature-tree pane on assembly / drawing tabs.
    pub(crate) fn editor_tree_ui(&mut self, ui: &mut egui::Ui, u: &mut UiCtx) -> bool {
        match self.active_kind() {
            DocKind::PartStudio => false,
            DocKind::Assembly => {
                let id = self.active_tab;
                let Some(item) = self.session.doc.assemblies.iter().find(|a| a.id.0 == id) else { return false };
                let ed = self.editors.asm.entry(id).or_default();
                let items = ed.tree(&item.assembly);
                self.editors.tree_state.selected = ed.selected_tree_ids();
                ui.label(egui::RichText::new(&item.name).strong());
                ui.separator();
                let cmds = tree_view::show_list(ui, &items, None, &mut self.editors.tree_state, u.theme);
                tree_view::fill_rest(ui, &mut self.editors.tree_state);
                for c in cmds {
                    if matches!(c, TreeCommand::Hover(_)) {
                        continue;
                    }
                    if let Some(((), ev)) = self.with_assembly(|ed, asm, lib| ((), ed.handle_tree(&c, asm, lib))) {
                        let mut out = Vec::new();
                        self.asm_events(ev, &mut out);
                        push_ui_events(out, u);
                    }
                }
                true
            }
            DocKind::Drawing => {
                ui.label(egui::RichText::new("Drawing").strong());
                ui.label(egui::RichText::new("Views and annotations are edited on the sheet; see the Properties pane.").color(u.theme.ui.text_weak));
                true
            }
        }
    }

    /// Properties pane on assembly / drawing tabs.
    pub(crate) fn editor_panel(&mut self, ui: &mut egui::Ui, u: &mut UiCtx) -> bool {
        let mut out = Vec::new();
        match self.active_kind() {
            DocKind::PartStudio => return false,
            DocKind::Assembly => {
                if let Some(((), ev)) = self.with_assembly(|ed, asm, lib| ((), ed.ui_panel(ui, asm, lib))) {
                    self.asm_events(ev, &mut out);
                }
            }
            DocKind::Drawing => {
                if let Some(((), ev)) = self.with_drawing(|ed, d, _| ((), ed.ui_panel(ui, d))) {
                    self.drawing_events(ev, &mut out);
                }
            }
        }
        push_ui_events(out, u);
        true
    }

    /// Graphics area for drawing tabs (assemblies use the 3D viewport).
    pub(crate) fn editor_central_ui(&mut self, ui: &mut egui::Ui, u: &mut UiCtx) -> bool {
        if self.active_kind() != DocKind::Drawing {
            return false;
        }
        let theme = u.theme.clone();
        let mut out = Vec::new();
        if let Some(((), ev)) = self.with_drawing(|ed, d, src| ((), ed.ui(ui, d, src, &theme))) {
            self.drawing_events(ev, &mut out);
        }
        push_ui_events(out, u);
        true
    }
}

#[allow(clippy::too_many_arguments)]
fn commit_tab_edit<T: Clone + PartialEq>(
    session: &mut cad_model::Session,
    bases: &mut HashMap<u64, T>,
    id: u64,
    label: &'static str,
    changed: bool,
    work: T,
    base: T,
    apply: impl Fn(&mut cad_model::Document, T),
) {
    if changed && work != base {
        apply(&mut session.doc, base);
        let committed = work.clone();
        session.edit(label, |doc| apply(doc, committed));
        bases.insert(id, work);
    } else {
        apply(&mut session.doc, work);
    }
}

fn push_ui_events(out: Vec<BackendEvent>, u: &mut UiCtx) {
    for e in out {
        match e {
            BackendEvent::Notify(n) => u.queue.push(crate::commands::AppCommand::Notify(n)),
            BackendEvent::ZoomFit => u.queue.push(crate::commands::AppCommand::Camera(crate::commands::CameraCommand::ZoomFit)),
            BackendEvent::SetSelection(v) => u.queue.push(crate::commands::AppCommand::Selection(crate::commands::SelectionCommand::Set(v))),
            _ => {}
        }
    }
}
