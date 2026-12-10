//! Two-point calibration tool: click two points on the picture, type the real distance.

use crate::sketch_mode::cursor::Cursor;
use crate::sketch_mode::dim_value::parse_length;
use crate::sketch_mode::infer::InferRequest;
use crate::sketch_mode::tools::{option_field, Preview, PreviewCx, Tool, ToolCx, ToolKind};
use crate::scene::DecorRole;
use cad_core::DVec2;
use cad_sketch::Sketch;

pub struct CalibrateTool {
    underlay: u64,
    pts: Vec<DVec2>,
    distance: String,
}

impl CalibrateTool {
    pub fn new(underlay: u64) -> Self {
        CalibrateTool { underlay, pts: vec![], distance: String::new() }
    }

    fn apply(&mut self, cx: &mut ToolCx) {
        let [a, b] = [self.pts[0], self.pts[1]];
        let d = match parse_length(&self.distance, cx.units, cx.vars) {
            Ok(d) => d,
            Err(e) => return cx.fail("Calibrate", e),
        };
        let Some(u) = cx.sk.underlays.iter_mut().find(|u| u.id == self.underlay) else { return };
        match u.calibrate(a, b, d) {
            Ok(()) => {
                cx.mark();
                cx.status = Some(format!("Image scaled: the two points are now {} apart", cx.units.fmt_length(d)));
                cx.exit_tool = true;
            }
            Err(e) => cx.fail("Calibrate", e),
        }
    }
}

impl Tool for CalibrateTool {
    fn kind(&self) -> ToolKind {
        ToolKind::CalibrateImage
    }
    fn hint(&self) -> String {
        match self.pts.len() {
            0 => "Calibrate image: click the first point of a known distance on the picture".into(),
            1 => "Click the second point".into(),
            _ => "Type the real distance between the two points and press Enter".into(),
        }
    }
    fn inference(&self) -> Option<InferRequest> {
        None
    }
    fn click(&mut self, cx: &mut ToolCx, c: &Cursor) {
        let _ = cx;
        if self.pts.len() < 2 {
            self.pts.push(c.pos);
        }
    }
    fn finish(&mut self, cx: &mut ToolCx) -> bool {
        if self.pts.len() == 2 {
            self.apply(cx);
            return true;
        }
        false
    }
    fn escape(&mut self, cx: &mut ToolCx) -> bool {
        let _ = cx;
        self.pts.pop().is_some()
    }
    fn preview(&self, sk: &Sketch, c: &Cursor, pcx: &PreviewCx, out: &mut Preview) {
        let _ = sk;
        let mut pts = self.pts.clone();
        if pts.len() < 2 {
            pts.push(c.pos);
        }
        if pts.len() == 2 {
            out.line(pts.clone(), DecorRole::Preview, true);
            out.label((pts[0] + pts[1]) * 0.5, pcx.units.fmt_length((pts[1] - pts[0]).length()));
        }
    }
    fn set_text_input(&mut self, text: &str) {
        self.distance = text.to_string();
    }
    fn options_ui(&mut self, ui: &mut egui::Ui, cx: &mut ToolCx) -> bool {
        if self.pts.len() < 2 {
            ui.label(format!("Points picked: {}/2", self.pts.len()));
            return false;
        }
        let valid = parse_length(&self.distance, cx.units, cx.vars).map(|_| ());
        let r = option_field(ui, "Real distance", &mut self.distance, valid);
        if ui.button("Apply").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            self.apply(cx);
        }
        r
    }
}
