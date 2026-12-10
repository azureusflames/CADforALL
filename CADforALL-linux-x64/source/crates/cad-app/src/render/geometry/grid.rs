//! Ground grid on the XY plane and origin triad.

use super::quads;
use crate::render::camera::Camera;
use crate::render::gpu::types::QuadVertex;
use crate::theme::color_util::linear_unmul;
use crate::theme::Theme;
use cad_core::DVec3;

/// "Nice" grid step (1, 2, 5 × 10^n) so roughly `target` lines span the view.
pub fn auto_spacing(view_size: f64, target: f64) -> f64 {
    let raw = (view_size / target).max(1e-6);
    let mag = 10f64.powf(raw.log10().floor());
    let n = raw / mag;
    let nice = if n < 1.5 { 1.0 } else if n < 3.5 { 2.0 } else if n < 7.5 { 5.0 } else { 10.0 };
    nice * mag
}

pub fn grid(out: &mut Vec<QuadVertex>, cam: &Camera, theme: &Theme, spacing: Option<f64>) {
    let view = cam.half_height() * 2.0;
    let step = spacing.unwrap_or_else(|| auto_spacing(view, 20.0)).max(1e-6);
    let half_lines = 40i64;
    let extent = step * half_lines as f64;
    // centre the grid near the point the camera looks at, snapped to the major step
    let major = step * 5.0;
    let cx = (cam.target.x / major).round() * major;
    let cy = (cam.target.y / major).round() * major;
    let minor = theme.viewport.grid_minor;
    let majorc = theme.viewport.grid_major;
    for i in -half_lines..=half_lines {
        let o = i as f64 * step;
        let is_major = ((cx + o) / step).round() as i64 % 5 == 0;
        let fade = 1.0 - (i.abs() as f32 / half_lines as f32).powi(2);
        let c = linear_unmul(if is_major { majorc } else { minor }, fade);
        let w = if is_major { 1.2 } else { 1.0 };
        quads::segment(out, DVec3::new(cx + o, cy - extent, 0.0), DVec3::new(cx + o, cy + extent, 0.0), c, w, 0.0);
        let is_major_y = ((cy + o) / step).round() as i64 % 5 == 0;
        let c = linear_unmul(if is_major_y { majorc } else { minor }, fade);
        quads::segment(out, DVec3::new(cx - extent, cy + o, 0.0), DVec3::new(cx + extent, cy + o, 0.0), c, w, 0.0);
    }
}

/// Small XYZ triad at the world origin, sized relative to the view.
pub fn triad(out: &mut Vec<QuadVertex>, cam: &Camera, theme: &Theme) {
    let len = cam.half_height() * 0.12;
    let v = &theme.viewport;
    for (dir, c) in [(DVec3::X, v.axis_x), (DVec3::Y, v.axis_y), (DVec3::Z, v.axis_z)] {
        quads::segment(out, DVec3::ZERO, dir * len, linear_unmul(c, 1.0), 2.5, 2.0); // bias in px (quad.wgsl pull_to_eye)
    }
    quads::point(out, DVec3::ZERO, linear_unmul(v.vertex, 1.0), 6.0, 2.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spacing_is_nice() {
        assert_eq!(auto_spacing(200.0, 20.0), 10.0);
        assert_eq!(auto_spacing(50.0, 20.0), 2.0);
        assert_eq!(auto_spacing(90.0, 20.0), 5.0);
    }
}
