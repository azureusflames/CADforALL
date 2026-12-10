//! The "Section view" window: planes (default planes, a selected face /
//! plane, or a custom normal), offset sliders, flip, up to three planes and
//! the box mode.

use super::state::{SectionPlane, SectionView};
use crate::app::state::AppState;
use crate::scene::{RenderScene, SceneRef};
use cad_core::DVec3;
use cad_inspect::section::SectionMode;

/// Plane through a selected face (area-weighted normal and centroid) or datum plane.
pub fn plane_from_selection(scene: &RenderScene, sel: &[SceneRef]) -> Option<SectionPlane> {
    for r in sel {
        match *r {
            SceneRef::Face { body, face } => {
                let b = scene.body(body)?;
                let (mut n, mut c, mut a) = (DVec3::ZERO, DVec3::ZERO, 0.0);
                for i in b.face_triangles(face) {
                    let [p, q, r] = b.mesh.triangle(i);
                    let cr = (q - p).cross(r - p);
                    let ar = cr.length() * 0.5;
                    n += cr * 0.5;
                    c += (p + q + r) / 3.0 * ar;
                    a += ar;
                }
                if a > 0.0 && n.length() > 1e-12 {
                    return Some(SectionPlane { label: "Face".into(), origin: c / a, normal: n.normalize(), offset: 0.0, flip: false });
                }
            }
            SceneRef::Plane(id) => {
                if let Some(p) = scene.planes.iter().find(|p| p.id == id) {
                    return Some(SectionPlane { label: "Plane".into(), origin: p.origin, normal: p.normal(), offset: 0.0, flip: false });
                }
            }
            _ => {}
        }
    }
    None
}

fn plane_row(ui: &mut egui::Ui, i: usize, pl: &mut SectionPlane, scene: &RenderScene, sel: &[SceneRef]) -> bool {
    let mut remove = false;
    ui.horizontal(|ui| {
        ui.strong(format!("Plane {}", i + 1));
        egui::ComboBox::from_id_salt(("section_src", i)).selected_text(pl.label.clone()).show_ui(ui, |ui| {
            for p in [SectionPlane::front(), SectionPlane::top(), SectionPlane::right()] {
                if ui.selectable_label(pl.label == p.label, p.label.clone()).clicked() {
                    *pl = p;
                }
            }
            if ui.selectable_label(pl.label == "Custom", "Custom").clicked() {
                pl.label = "Custom".into();
            }
        });
        let from_sel = plane_from_selection(scene, sel);
        if ui.add_enabled(from_sel.is_some(), egui::Button::new("Use selection")).on_hover_text("Cut at the selected planar face or plane").clicked() {
            *pl = from_sel.expect("enabled");
        }
        if i > 0 && ui.small_button("✖").on_hover_text("Remove this plane").clicked() {
            remove = true;
        }
    });
    if pl.label == "Custom" {
        ui.horizontal(|ui| {
            ui.label("Normal");
            let mut n = pl.normal;
            for v in [&mut n.x, &mut n.y, &mut n.z] {
                ui.add(egui::DragValue::new(v).speed(0.01).range(-1.0..=1.0));
            }
            if n.length() > 1e-6 {
                pl.normal = n.normalize();
            }
        });
    }
    let (lo, hi) = pl.offset_range(&scene.bbox());
    ui.horizontal(|ui| {
        ui.label("Offset");
        ui.add(egui::Slider::new(&mut pl.offset, lo..=hi).suffix(" mm").max_decimals(2));
        ui.checkbox(&mut pl.flip, "Flip");
    });
    remove
}

pub fn show(ctx: &egui::Context, s: &mut AppState) {
    let sv: &mut SectionView = &mut s.viewport.section;
    if !sv.window_open {
        return;
    }
    let view = s.backend.view();
    let scene = view.scene;
    let sel = s.highlights.selected.clone();
    let mut open = true;
    egui::Window::new("Section view").open(&mut open).resizable(false).default_width(380.0).show(ctx, |ui| {
        ui.checkbox(&mut sv.enabled, "Show section");
        ui.label(egui::RichText::new("Drag the arrow in the viewport to move the active plane. The model is not changed.").weak());
        ui.separator();
        let mut remove = None;
        for (i, pl) in sv.planes.iter_mut().enumerate() {
            if plane_row(ui, i, pl, scene, &sel) {
                remove = Some(i);
            }
        }
        if let Some(i) = remove {
            sv.planes.remove(i);
        }
        sv.active = sv.active.min(sv.planes.len().saturating_sub(1));
        ui.separator();
        ui.horizontal(|ui| {
            if sv.planes.len() < 3 && ui.button("➕ Add plane").clicked() {
                let next = [SectionPlane::front(), SectionPlane::right(), SectionPlane::top()].into_iter().find(|p| !sv.planes.iter().any(|q| q.label == p.label)).unwrap_or_else(SectionPlane::top);
                sv.planes.push(next);
                sv.active = sv.planes.len() - 1;
            }
            if sv.planes.len() > 1 {
                ui.label("Handle:");
                for i in 0..sv.planes.len() {
                    ui.selectable_value(&mut sv.active, i, format!("{}", i + 1));
                }
            }
        });
        if sv.planes.len() > 1 {
            ui.horizontal(|ui| {
                ui.label("Box:");
                ui.selectable_value(&mut sv.mode, SectionMode::KeepInside, "Keep inside").on_hover_text("Remove what any plane removes");
                ui.selectable_value(&mut sv.mode, SectionMode::CutCorner, "Cut corner").on_hover_text("Remove only where all planes overlap");
            });
        }
        ui.checkbox(&mut sv.hatch, "Hatch caps");
        if sv.enabled {
            let u = &s.settings.units;
            let f = u.length.from_internal(1.0);
            ui.label(format!("Cut area: {:.*} {}²", u.length_decimals, s.viewport.section_rt.cap_area * f * f, u.length.suffix()));
        }
    });
    if !open {
        let sv = &mut s.viewport.section;
        sv.window_open = false;
        sv.enabled = false;
    }
}
