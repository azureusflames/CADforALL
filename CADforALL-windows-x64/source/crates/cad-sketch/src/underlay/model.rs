//! Underlay placement, calibration and creation from file bytes.

use super::blob::ImageData;
use super::decode::{decode_rgba, sniff_format, ImageFormat, RgbaImage};
use cad_core::DVec2;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Larger image files are refused (the document embeds them).
pub const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;
/// Larger image files are accepted with a warning.
pub const WARN_IMAGE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum UnderlayError {
    #[error("image is {0} bytes; the limit for embedded images is {MAX_IMAGE_BYTES} bytes (8 MiB) — scale it down first")]
    TooLarge(usize),
    #[error("cannot read image: {0}")]
    Decode(String),
    #[error("calibration points must be distinct and the distance positive")]
    BadCalibration,
}

fn one() -> f32 {
    1.0
}
fn yes() -> bool {
    true
}

/// A picture on the sketch plane. The image's lower-left pixel corner sits at
/// `origin`; its bottom edge points along `rotation`; one pixel is `scale` mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImageUnderlay {
    pub id: u64,
    pub name: String,
    pub format: ImageFormat,
    pub width_px: u32,
    pub height_px: u32,
    pub origin: DVec2,
    /// Millimetres per pixel.
    pub scale: f64,
    #[serde(default)]
    pub rotation: f64,
    #[serde(default = "one")]
    pub opacity: f32,
    #[serde(default)]
    pub locked: bool,
    #[serde(default = "yes")]
    pub visible: bool,
    /// Also draw the picture when the sketch is not being edited.
    #[serde(default)]
    pub show_outside_edit: bool,
    pub data: ImageData,
}

impl ImageUnderlay {
    /// Create from PNG/JPEG file bytes, `width_mm` wide, centred on `center`.
    /// Returns a warning text for large files.
    pub fn from_bytes(id: u64, name: &str, bytes: Vec<u8>, width_mm: f64, center: DVec2) -> Result<(Self, Option<String>), UnderlayError> {
        if bytes.len() > MAX_IMAGE_BYTES {
            return Err(UnderlayError::TooLarge(bytes.len()));
        }
        let format = sniff_format(&bytes).ok_or_else(|| UnderlayError::Decode("not a PNG or JPEG file".into()))?;
        let img = decode_rgba(&bytes).map_err(UnderlayError::Decode)?;
        let warn = (bytes.len() > WARN_IMAGE_BYTES).then(|| {
            format!("image is {:.1} MiB and is stored inside the document (makes the file larger)", bytes.len() as f64 / 1048576.0)
        });
        let scale = if width_mm > 0.0 { width_mm / f64::from(img.width.max(1)) } else { 0.1 };
        let size = DVec2::new(f64::from(img.width), f64::from(img.height)) * scale;
        let u = ImageUnderlay {
            id,
            name: name.to_string(),
            format,
            width_px: img.width,
            height_px: img.height,
            origin: center - size * 0.5,
            scale,
            rotation: 0.0,
            opacity: 0.6,
            locked: false,
            visible: true,
            show_outside_edit: false,
            data: ImageData::new(bytes),
        };
        Ok((u, warn))
    }

    pub fn decode(&self) -> Result<RgbaImage, String> {
        decode_rgba(self.data.bytes())
    }

    /// Unit vectors along the image's bottom edge and left edge (upwards).
    pub fn axes(&self) -> (DVec2, DVec2) {
        let (s, c) = self.rotation.sin_cos();
        (DVec2::new(c, s), DVec2::new(-s, c))
    }

    /// Size in mm.
    pub fn size(&self) -> DVec2 {
        DVec2::new(f64::from(self.width_px), f64::from(self.height_px)) * self.scale
    }

    /// Corners: lower-left, lower-right, upper-right, upper-left (sketch coordinates).
    pub fn corners(&self) -> [DVec2; 4] {
        let (u, v) = self.axes();
        let s = self.size();
        [self.origin, self.origin + u * s.x, self.origin + u * s.x + v * s.y, self.origin + v * s.y]
    }

    pub fn center(&self) -> DVec2 {
        let c = self.corners();
        (c[0] + c[2]) * 0.5
    }

    /// Image-relative coordinates (0..1 across, 0..1 up) of a sketch point.
    pub fn to_uv(&self, p: DVec2) -> DVec2 {
        let (u, v) = self.axes();
        let s = self.size();
        let d = p - self.origin;
        DVec2::new(d.dot(u) / s.x.max(1e-300), d.dot(v) / s.y.max(1e-300))
    }

    pub fn contains(&self, p: DVec2) -> bool {
        let uv = self.to_uv(p);
        (0.0..=1.0).contains(&uv.x) && (0.0..=1.0).contains(&uv.y)
    }

    /// Two-point calibration: `a` and `b` are sketch points picked on the image
    /// (e.g. the ends of a known dimension) that are really `distance` mm apart.
    /// Scales the image about `a`, so `a` stays where it is.
    pub fn calibrate(&mut self, a: DVec2, b: DVec2, distance: f64) -> Result<(), UnderlayError> {
        let cur = (b - a).length();
        if cur < 1e-12 || !(distance > 0.0 && distance.is_finite()) {
            return Err(UnderlayError::BadCalibration);
        }
        let k = distance / cur;
        self.scale *= k;
        self.origin = a + (self.origin - a) * k;
        Ok(())
    }

    /// Rotate about the image centre by `delta` radians.
    pub fn rotate_about_center(&mut self, delta: f64) {
        let c = self.center();
        let (s, co) = delta.sin_cos();
        let d = self.origin - c;
        self.origin = c + DVec2::new(co * d.x - s * d.y, s * d.x + co * d.y);
        self.rotation += delta;
    }
}

#[cfg(test)]
mod tests {
    use super::super::decode::test_png;
    use super::*;

    #[test]
    fn create_place_and_calibrate() {
        let (mut u, warn) = ImageUnderlay::from_bytes(1, "t", test_png(200, 100), 100.0, DVec2::ZERO).unwrap();
        assert!(warn.is_none());
        assert!((u.size() - DVec2::new(100.0, 50.0)).length() < 1e-12);
        assert!((u.center()).length() < 1e-12);
        // two points 50 mm apart on the picture are really 25 mm apart
        let a = DVec2::new(-25.0, 0.0);
        u.calibrate(a, DVec2::new(25.0, 0.0), 25.0).unwrap();
        assert!((u.size().x - 50.0).abs() < 1e-9);
        assert!((u.to_uv(a) - DVec2::new(0.25, 0.5)).length() < 1e-9, "a stays on the same picture spot");
        u.rotate_about_center(std::f64::consts::FRAC_PI_2);
        let c = u.corners();
        assert!(((c[1] - c[0]).normalize() - DVec2::Y).length() < 1e-9);
        assert!(u.calibrate(a, a, 3.0).is_err());
    }

    #[test]
    fn size_limit() {
        let big = vec![0u8; MAX_IMAGE_BYTES + 1];
        assert!(matches!(ImageUnderlay::from_bytes(1, "b", big, 10.0, DVec2::ZERO), Err(UnderlayError::TooLarge(_))));
    }
}
