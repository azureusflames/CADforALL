//! Per-frame uniform block construction.

use super::camera::Camera;
use super::gpu::types::Uniforms;
use crate::settings::viewport::ViewportSettings;
use crate::theme::color_util::linear_unmul;
use crate::theme::Theme;
use cad_core::DVec3;

fn v4(v: DVec3, w: f32) -> [f32; 4] {
    [v.x as f32, v.y as f32, v.z as f32, w]
}

pub fn build(cam: &Camera, size_px: [u32; 2], theme: &Theme, vp: &ViewportSettings) -> Uniforms {
    let aspect = size_px[0].max(1) as f64 / size_px[1].max(1) as f64;
    let vpm = cam.view_proj(aspect).as_mat4().to_cols_array_2d();
    let light = if vp.lighting.headlight {
        // from the upper left behind the viewer
        (-cam.forward() * 0.6 + cam.up() * 0.9 - cam.right() * 0.35).normalize()
    } else {
        DVec3::new(0.4, -0.6, 0.8).normalize()
    };
    let (top, bottom) = if vp.gradient_background {
        (theme.viewport.bg_top, theme.viewport.bg_bottom)
    } else {
        (theme.viewport.bg_bottom, theme.viewport.bg_bottom)
    };
    let l = &vp.lighting;
    Uniforms {
        view_proj: vpm,
        eye: v4(cam.eye(), if cam.is_ortho() { 1.0 } else { 0.0 }),
        // w: world units per pixel (ortho) or per pixel per unit of view depth
        // (perspective); lets the quad shader bias edges by a pixel amount.
        forward: v4(cam.forward(), world_per_px(cam, size_px[1])),
        light_dir: v4(light, 0.0),
        viewport: [size_px[0] as f32, size_px[1] as f32, 1.0 / size_px[0].max(1) as f32, 1.0 / size_px[1].max(1) as f32],
        lighting: [l.ambient, l.diffuse, l.specular, l.shininess],
        bg_top: linear_unmul(top, 1.0),
        bg_bottom: linear_unmul(bottom, 1.0),
        // set by the viewport when a section view is active
        section: [[0.0; 4]; 3],
        section_info: [0.0; 4],
    }
}

fn world_per_px(cam: &Camera, height_px: u32) -> f32 {
    let wpp = cam.world_per_point(height_px as f32);
    if cam.is_ortho() {
        wpp as f32
    } else {
        let depth = (cam.eye() - cam.target).length().max(1e-9);
        (wpp / depth) as f32
    }
}
