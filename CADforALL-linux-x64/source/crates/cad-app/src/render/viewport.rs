//! The interactive 3D viewport widget: navigation, picking, GPU callback, overlays.

use super::camera::controller::{handle_input, NavState};
use super::camera::{standard_view::rotation_from_eye_dir, Camera, CameraAnimation, StandardView};
use super::geometry::{dynamic, statics::StaticCache, style::GeoStyle};
use super::gpu::{ViewportCallback, ViewportFrame};
use super::pick::{PickOptions, Picker};
use super::{overlay, uniforms, view_cube};
use crate::scene::pick_result::SelectKind;
use crate::scene::{Highlights, PickResult, RenderScene};
use crate::settings::Settings;
use crate::theme::Theme;
use cad_core::DVec3;
use egui::{Rect, Sense, Ui};

pub struct ViewportInputs<'a> {
    pub scene: &'a RenderScene,
    pub highlights: &'a Highlights,
    pub theme: &'a Theme,
    pub settings: &'a Settings,
    /// Restrict picking (e.g. while a dialog selection field is active).
    pub pick_filter: Option<Vec<SelectKind>>,
}

#[derive(Debug)]
pub struct ViewportOutput {
    pub hovered: Option<PickResult>,
    /// Primary click: (hit, additive modifier held).
    pub clicked: Option<(Option<PickResult>, bool)>,
    pub double_clicked: Option<PickResult>,
    /// World point under the cursor (surface or target plane).
    pub cursor_world: Option<DVec3>,
    /// Viewport rectangle (screen points).
    pub rect: Rect,
    /// Cursor position when over the viewport (not over the view cube, not navigating).
    pub hover_pos: Option<egui::Pos2>,
}

impl Default for ViewportOutput {
    fn default() -> Self {
        Self { hovered: None, clicked: None, double_clicked: None, cursor_world: None, rect: Rect::NOTHING, hover_pos: None }
    }
}

pub struct Viewport3d {
    pub camera: Camera,
    nav: NavState,
    anim: Option<CameraAnimation>,
    picker: Picker,
    statics: StaticCache,
    gpu_available: bool,
    fitted_revision: Option<u64>,
    pending_fit: bool,
    /// Live section view (state edited by the Section view window).
    pub section: super::section::SectionView,
    pub section_rt: super::section::SectionRuntime,
    /// Analysis overlay (print checks) set by the graphics pane each frame.
    pub analysis: Option<std::sync::Arc<crate::scene::analysis::AnalysisOverlay>>,
    /// Image underlays set by the graphics pane each frame (ADR-031).
    pub underlays: Vec<crate::scene::underlay::UnderlayQuad>,
}

impl Viewport3d {
    pub fn new(gpu_available: bool) -> Self {
        Self {
            camera: Camera::default(),
            nav: NavState::default(),
            anim: None,
            picker: Picker::default(),
            statics: StaticCache::default(),
            gpu_available,
            fitted_revision: None,
            pending_fit: true,
            section: Default::default(),
            section_rt: Default::default(),
            analysis: None,
            underlays: Vec::new(),
        }
    }

    fn animate_to(&mut self, to: Camera, now: f64, ms: u32) {
        self.anim = Some(CameraAnimation::new(self.camera, to, now, ms as f64 / 1000.0));
    }

    pub fn set_view(&mut self, v: StandardView, scene: &RenderScene, now: f64, ms: u32) {
        let mut to = self.camera;
        to.rot = v.rotation();
        to.fit(&scene.bbox());
        self.animate_to(to, now, ms);
    }

    pub fn zoom_fit(&mut self, scene: &RenderScene, now: f64, ms: u32) {
        let mut to = self.camera;
        to.fit(&scene.bbox());
        self.animate_to(to, now, ms);
    }

    pub fn normal_to(&mut self, normal: DVec3, up: DVec3, now: f64, ms: u32) {
        let mut to = self.camera;
        to.rot = rotation_from_eye_dir(normal, up);
        self.animate_to(to, now, ms);
    }

    pub fn zoom_step(&mut self, factor: f64) {
        self.camera.zoom_at(factor, None);
    }

    /// Request a zoom-fit on the next frame (e.g. after loading a document).
    pub fn request_fit(&mut self) {
        self.pending_fit = true;
    }

    fn tick_animation(&mut self, ui: &Ui, now: f64) {
        if let Some(a) = self.anim {
            let (c, done) = a.sample(now);
            self.camera = c;
            if done {
                self.anim = None;
            } else {
                ui.ctx().request_repaint();
            }
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, inp: &ViewportInputs) -> ViewportOutput {
        let rect = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        let now = ui.input(|i| i.time);
        let vp = &inp.settings.viewport;
        self.camera.projection = vp.projection;
        self.camera.fov = (vp.fov_deg as f64).to_radians().clamp(0.1, 2.5);
        let bbox = inp.scene.bbox();
        if !bbox.is_empty() {
            self.camera.scene_radius = (bbox.diagonal() * 0.5).max(1.0) + (self.camera.target - bbox.center()).length();
        }
        if self.pending_fit || self.fitted_revision.is_none() {
            self.camera.fit(&bbox);
            self.pending_fit = false;
            self.fitted_revision = Some(inp.scene.revision);
        }
        self.tick_animation(ui, now);

        let mut out = ViewportOutput { rect, ..Default::default() };
        let cam_now = self.camera;
        let grabbed = !self.nav.is_dragging() && super::section::interact(&mut self.section_rt, &mut self.section, &resp, rect, &cam_now, &bbox);
        let picker = &mut self.picker;
        // picking ignores geometry the section view cut away
        let scene = self.section_rt.pick_scene(inp.scene, &self.section);
        let moved = !grabbed && handle_input(&mut self.camera, &mut self.nav, &resp, rect, &inp.settings.mouse, &mut |p| picker.surface_point(scene, &cam_now, rect, p));
        if moved {
            self.anim = None;
        }
        let cube_area = view_cube::area(rect);
        let busy = self.nav.is_dragging() || self.anim.is_some() || grabbed;
        if let Some(pos) = resp.hover_pos().filter(|p| !busy && !(vp.show_view_cube && cube_area.contains(*p))) {
            let opt = PickOptions {
                tolerance: inp.settings.mouse.pick_tolerance,
                filter: inp.pick_filter.clone(),
                planes: vp.show_planes,
                edges: vp.show_edges,
                vertices: true,
            };
            out.hovered = self.picker.pick(scene, &self.camera, rect, pos, &opt);
            out.hover_pos = Some(pos);
            let ray = self.camera.ray_screen(rect, pos);
            out.cursor_world = Some(out.hovered.map(|h| h.point).unwrap_or_else(|| super::camera::controller::target_plane_point(&self.camera, &ray)));
        }
        let additive = ui.input(|i| i.modifiers.shift || i.modifiers.command || i.modifiers.ctrl);
        if resp.clicked_by(egui::PointerButton::Primary) && !grabbed {
            out.clicked = Some((out.hovered, additive));
        }
        if resp.double_clicked() {
            out.double_clicked = out.hovered;
        }

        let scene = inp.scene;
        self.paint(ui, rect, inp);
        if vp.show_view_cube
            && let Some(v) = view_cube::show(ui, rect, &self.camera, inp.theme) {
                self.set_view(v, scene, now, inp.settings.mouse.view_animation_ms);
            }
        out
    }

    fn paint(&mut self, ui: &mut Ui, rect: Rect, inp: &ViewportInputs) {
        let painter = ui.painter_at(rect);
        if !self.gpu_available {
            painter.rect_filled(rect, 0.0, inp.theme.viewport.bg_bottom);
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, "3D view needs the wgpu renderer", egui::FontId::proportional(16.0), inp.theme.ui.error);
            return;
        }
        let ppp = ui.ctx().pixels_per_point();
        let size_px = [(rect.width() * ppp).round().max(1.0) as u32, (rect.height() * ppp).round().max(1.0) as u32];
        let style = GeoStyle::new(inp.theme, &inp.settings.viewport);
        let statics = self.statics.get(inp.scene, &style);
        let dynamic = dynamic::build(&dynamic::DynInputs {
            scene: inp.scene,
            highlights: inp.highlights,
            theme: inp.theme,
            vp: &inp.settings.viewport,
            cam: &self.camera,
        });
        let mut uniforms = uniforms::build(&self.camera, size_px, inp.theme, &inp.settings.viewport);
        (uniforms.section, uniforms.section_info) = super::section::uniforms(&self.section, inp.scene);
        let (caps, cap_lines) = self.section_rt.caps(inp.scene, &self.section, inp.theme);
        let analysis = self.section_rt.analysis(self.analysis.as_deref());
        let extra = super::gpu::extra::ExtraGeometry { caps, cap_lines, analysis };
        let frame = ViewportFrame {
            size_px,
            msaa: inp.settings.viewport.msaa,
            uniforms,
            statics,
            dynamic,
            extra,
            underlays: self.underlays.clone(),
        };
        painter.add(eframe::egui_wgpu::Callback::new_paint_callback(rect, ViewportCallback { frame }));
        overlay::paint(&painter, rect, &self.camera, inp.scene, inp.highlights, inp.theme, inp.settings.viewport.show_planes);
        let hover = ui.input(|i| i.pointer.hover_pos());
        super::section::paint_handle(&painter, &self.section_rt, &self.section, (&self.camera, rect), &inp.scene.bbox(), inp.theme, hover);
        if let Some(a) = &self.analysis {
            super::analysis_legend::paint(&painter, rect, a, inp.theme);
        }
    }
}
