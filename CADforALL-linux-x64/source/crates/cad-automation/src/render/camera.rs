//! Orthographic view frames for snapshots.

use crate::protocol::{CmdError, CmdResult};
use cad_core::DVec3;
use serde_json::Value;

/// `dir` points from the model toward the viewer; `right`/`up` span the image.
#[derive(Clone, Copy, Debug)]
pub struct ViewFrame {
    pub name: &'static str,
    pub dir: DVec3,
    pub right: DVec3,
    pub up: DVec3,
}

impl ViewFrame {
    pub fn from_dir(name: &'static str, dir: DVec3) -> Self {
        let dir = dir.normalize();
        let up_hint = if dir.cross(DVec3::Z).length() < 1e-6 { if dir.z > 0.0 { DVec3::Y } else { DVec3::NEG_Y } } else { DVec3::Z };
        let right = up_hint.cross(dir).normalize();
        let up = dir.cross(right).normalize();
        ViewFrame { name, dir, right, up }
    }
}

/// Parse "iso" | "front" | "back" | "top" | "bottom" | "left" | "right" | "dimetric" | [dx, dy, dz].
pub fn parse_view(v: Option<&Value>) -> CmdResult<ViewFrame> {
    let Some(v) = v else { return Ok(ViewFrame::from_dir("iso", DVec3::new(1.0, -1.0, 1.0))) };
    if let Some(a) = v.as_array() {
        let c: Vec<f64> = a.iter().filter_map(|x| x.as_f64()).collect();
        if c.len() == 3 && DVec3::new(c[0], c[1], c[2]).length() > 1e-12 {
            return Ok(ViewFrame::from_dir("custom", DVec3::new(c[0], c[1], c[2])));
        }
        return Err(CmdError::bad("a custom view is a direction [dx, dy, dz] from the model toward the eye"));
    }
    let s = v.as_str().unwrap_or("").trim().to_ascii_lowercase();
    let (name, d) = match s.as_str() {
        "iso" | "isometric" => ("iso", DVec3::new(1.0, -1.0, 1.0)),
        "iso_back" | "back_iso" => ("iso_back", DVec3::new(-1.0, 1.0, 1.0)),
        "iso_bottom" | "bottom_iso" => ("iso_bottom", DVec3::new(1.0, -1.0, -1.0)),
        "dimetric" => ("dimetric", DVec3::new(1.0, -2.0, 1.2)),
        "front" => ("front", DVec3::NEG_Y),
        "back" => ("back", DVec3::Y),
        "top" => ("top", DVec3::Z),
        "bottom" => ("bottom", DVec3::NEG_Z),
        "right" => ("right", DVec3::X),
        "left" => ("left", DVec3::NEG_X),
        _ => {
            return Err(CmdError::bad(format!("unknown view {v}"))
                .with_hint("use iso, iso_back, iso_bottom, dimetric, front, back, top, bottom, left, right or [dx, dy, dz]"))
        }
    };
    Ok(ViewFrame::from_dir(name, d))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn standard_frames_are_right_handed() {
        let f = parse_view(Some(&json!("front"))).unwrap();
        assert!((f.right - DVec3::X).length() < 1e-12 && (f.up - DVec3::Z).length() < 1e-12);
        let t = parse_view(Some(&json!("top"))).unwrap();
        assert!((t.right - DVec3::X).length() < 1e-12 && (t.up - DVec3::Y).length() < 1e-12);
        let r = parse_view(Some(&json!("right"))).unwrap();
        assert!((r.right - DVec3::Y).length() < 1e-12);
        assert!(parse_view(Some(&json!("sideways"))).is_err());
    }
}
