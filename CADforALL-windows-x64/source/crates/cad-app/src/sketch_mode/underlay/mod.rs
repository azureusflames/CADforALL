//! Image underlays in the sketch editor (ADR-031): insert, properties, calibration.

mod calibrate;
mod panel;

pub use calibrate::CalibrateTool;

use super::api::SketchEvent;
use super::editor::SketchEditor;
use cad_core::DVec2;
use cad_sketch::underlay::ImageUnderlay;

impl SketchEditor {
    /// Insert a picture from PNG/JPEG file bytes, 100 mm wide, centred on the
    /// cursor (or the sketch origin). One undo step.
    pub fn insert_underlay_bytes(&mut self, name: &str, bytes: Vec<u8>) -> Vec<SketchEvent> {
        let center = self.cursor.as_ref().map(|c| c.pos).unwrap_or(DVec2::ZERO);
        let mut warn = None;
        let mut err = None;
        let mut ev = self.edit_sketch(|sk| {
            let id = sk.alloc_id();
            match ImageUnderlay::from_bytes(id, name, bytes, 100.0, center) {
                Ok((u, w)) => {
                    warn = w;
                    sk.underlays.push(u);
                    true
                }
                Err(e) => {
                    err = Some(e.to_string());
                    false
                }
            }
        });
        if let Some(m) = err.or(warn) {
            ev.push(self.set_status(m));
        }
        ev
    }

    /// File dialog → [`Self::insert_underlay_bytes`].
    pub(super) fn insert_image_dialog(&mut self) -> Vec<SketchEvent> {
        let Some(path) = rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg"]).pick_file() else { return vec![] };
        match std::fs::read(&path) {
            Ok(b) => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "image".into());
                self.insert_underlay_bytes(&name, b)
            }
            Err(e) => vec![self.set_status(format!("Cannot read {}: {e}", path.display()))],
        }
    }

    /// Type the calibration distance (or other tool value) programmatically.
    pub fn set_calibration_distance(&mut self, text: &str) {
        if let Some(t) = self.tool.as_mut() {
            t.set_text_input(text);
        }
    }

    /// Start two-point calibration of underlay `id`.
    pub fn start_calibration(&mut self, id: u64) -> Vec<SketchEvent> {
        let mut ev = self.set_tool(super::tools::ToolKind::Select);
        self.tool = Some(Box::new(CalibrateTool::new(id)));
        ev.extend(self.refresh_status());
        ev
    }
}

#[cfg(test)]
mod tests {
    use crate::settings::units::UnitSettings;
    use crate::sketch_mode::SketchEditor;
    use cad_core::{DVec2, Plane};

    pub(super) fn png(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut e = png::Encoder::new(&mut out, w, h);
            e.set_color(png::ColorType::Rgb);
            let mut wr = e.write_header().unwrap();
            wr.write_image_data(&vec![90u8; (w * h * 3) as usize]).unwrap();
        }
        out
    }

    #[test]
    fn insert_and_undo() {
        let mut ed = SketchEditor::new(cad_sketch::Sketch::new(), Plane::XY, &UnitSettings::default());
        ed.insert_underlay_bytes("a.png", png(20, 10));
        assert_eq!(ed.sketch().underlays.len(), 1);
        assert!((ed.sketch().underlays[0].size() - DVec2::new(100.0, 50.0)).length() < 1e-9);
        ed.handle_action(crate::input::Action::Undo);
        assert!(ed.sketch().underlays.is_empty());
        ed.insert_underlay_bytes("bad.png", b"nope".to_vec());
        assert!(ed.sketch().underlays.is_empty());
        assert!(ed.status().contains("PNG"), "{}", ed.status());
    }
}
