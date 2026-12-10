//! Screen-space quad helpers for thick lines and round points.

use crate::render::gpu::types::QuadVertex;
use cad_core::DVec3;

fn f3(p: DVec3) -> [f32; 3] {
    [p.x as f32, p.y as f32, p.z as f32]
}

/// Push one thick line segment (6 vertices).
pub fn segment(out: &mut Vec<QuadVertex>, a: DVec3, b: DVec3, color: [f32; 4], width: f32, bias: f32) {
    let (a, b) = (f3(a), f3(b));
    let v = |end: f32, side: f32| QuadVertex { a, kind: 0.0, b, _pad: 0.0, color, params: [end, side, width, bias] };
    out.extend_from_slice(&[v(0.0, -1.0), v(1.0, -1.0), v(1.0, 1.0), v(0.0, -1.0), v(1.0, 1.0), v(0.0, 1.0)]);
}

pub fn polyline(out: &mut Vec<QuadVertex>, pts: &[DVec3], color: [f32; 4], width: f32, bias: f32) {
    for w in pts.windows(2) {
        segment(out, w[0], w[1], color, width, bias);
    }
}

/// Push a round point sprite (6 vertices).
pub fn point(out: &mut Vec<QuadVertex>, p: DVec3, color: [f32; 4], size: f32, bias: f32) {
    let c = f3(p);
    let v = |x: f32, y: f32| QuadVertex { a: c, kind: 1.0, b: c, _pad: 0.0, color, params: [x, y, size, bias] };
    out.extend_from_slice(&[v(-1.0, -1.0), v(1.0, -1.0), v(1.0, 1.0), v(-1.0, -1.0), v(1.0, 1.0), v(-1.0, 1.0)]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertex_counts() {
        let mut v = Vec::new();
        polyline(&mut v, &[DVec3::ZERO, DVec3::X, DVec3::Y], [1.0; 4], 2.0, 0.0);
        assert_eq!(v.len(), 12);
        point(&mut v, DVec3::ZERO, [1.0; 4], 5.0, 0.0);
        assert_eq!(v.len(), 18);
    }
}
