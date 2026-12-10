//! Image underlays as textured quads for the viewport (ADR-031).

use cad_core::{DVec3, Plane};
use cad_sketch::underlay::{ImageData, ImageUnderlay, RgbaImage};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// One picture to draw: corners lower-left, lower-right, upper-right, upper-left.
#[derive(Clone, Debug)]
pub struct UnderlayQuad {
    /// Content key of the picture (texture cache key).
    pub key: String,
    pub image: Arc<RgbaImage>,
    pub corners: [DVec3; 4],
    pub opacity: f32,
    /// Drawn over the model (sketch being edited) instead of depth-tested.
    pub on_top: bool,
}

/// Decoded pictures by content key (decoding a large JPEG takes a while).
fn decoded(data: &ImageData) -> Option<Arc<RgbaImage>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<Arc<RgbaImage>>>>> = OnceLock::new();
    let mut c = CACHE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    c.entry(data.key().to_string()).or_insert_with(|| cad_sketch::underlay::decode_rgba(data.bytes()).ok().map(Arc::new)).clone()
}

/// Quad of an underlay on `plane`, or None when hidden / undecodable.
pub fn quad(u: &ImageUnderlay, plane: &Plane, on_top: bool) -> Option<UnderlayQuad> {
    if !u.visible || u.opacity <= 0.0 {
        return None;
    }
    let image = decoded(&u.data)?;
    Some(UnderlayQuad { key: u.data.key().to_string(), image, corners: u.corners().map(|p| plane.to_world(p)), opacity: u.opacity.clamp(0.0, 1.0), on_top })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::DVec2;

    fn png() -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut e = png::Encoder::new(&mut out, 2, 2);
            e.set_color(png::ColorType::Rgba);
            let mut w = e.write_header().unwrap();
            w.write_image_data(&[255u8; 16]).unwrap();
        }
        out
    }

    #[test]
    fn quad_on_plane() {
        let (mut u, _) = ImageUnderlay::from_bytes(1, "p", png(), 10.0, DVec2::ZERO).unwrap();
        let plane = Plane::XY;
        let q = quad(&u, &plane, true).unwrap();
        assert!((q.corners[2] - DVec3::new(5.0, 5.0, 0.0)).length() < 1e-9);
        u.visible = false;
        assert!(quad(&u, &plane, true).is_none());
    }
}
