//! Text tool: type the text and pick the style in the panel, click to place it.

use super::fields::{align_row, font_combo};
use crate::sketch_mode::api::SketchHit;
use crate::sketch_mode::cursor::Cursor;
use crate::sketch_mode::dim_value::parse_length;
use crate::sketch_mode::tools::{option_field, Preview, PreviewCx, Tool, ToolCx, ToolKind};
use crate::scene::DecorRole;
use cad_sketch::{Geometry, HAlign, Sketch, SketchText, VAlign};

pub struct TextTool {
    text: String,
    height: String,
    font: String,
    bold: bool,
    italic: bool,
    halign: HAlign,
    valign: VAlign,
    focus: bool,
}

impl Default for TextTool {
    fn default() -> Self {
        TextTool {
            text: "Text".into(),
            height: "5 mm".into(),
            font: cad_text::BUILTIN_DEFAULT.into(),
            bold: false,
            italic: false,
            halign: HAlign::Left,
            valign: VAlign::Baseline,
            focus: true,
        }
    }
}

impl TextTool {
    /// Text entity data for an anchor (height parsed; expression kept when it uses variables).
    fn make(&self, anchor: u64, cx_units: &crate::settings::units::UnitSettings, vars: &std::collections::BTreeMap<String, cad_expr::Quantity>) -> Result<SketchText, String> {
        if self.text.trim().is_empty() {
            return Err("type some text first".into());
        }
        let h = parse_length(&self.height, cx_units, vars)?;
        if h <= 0.0 {
            return Err("text height must be positive".into());
        }
        let mut t = SketchText::new(anchor, self.text.clone(), h);
        if self.height.contains('#') {
            t.height_expr = self.height.trim().to_string();
        }
        t.font = self.font.clone();
        t.bold = self.bold;
        t.italic = self.italic;
        t.halign = self.halign;
        t.valign = self.valign;
        Ok(t)
    }
}

impl Tool for TextTool {
    fn kind(&self) -> ToolKind {
        ToolKind::Text
    }
    fn hint(&self) -> String {
        "Type the text in the panel, then click to place its anchor".into()
    }
    fn click(&mut self, cx: &mut ToolCx, c: &Cursor) {
        let t = match self.make(0, cx.units, cx.vars) {
            Ok(t) => t,
            Err(e) => return cx.fail("Text", e),
        };
        let a = cx.point_at(c);
        let id = cx.sk.add_entity(Geometry::Text(SketchText { anchor: a, ..t }));
        cx.flag(id);
        cx.mark();
        cx.sel.clear();
        cx.sel.add(SketchHit::Entity(id));
        cx.exit_tool = true;
    }
    fn preview(&self, sk: &Sketch, c: &Cursor, pcx: &PreviewCx, out: &mut Preview) {
        let _ = sk;
        if let Ok(t) = self.make(0, pcx.units, pcx.vars)
            && let Ok(l) = t.layout(c.pos)
        {
            let role = if pcx.construction { DecorRole::PreviewConstruction } else { DecorRole::Preview };
            for g in &l.glyphs {
                for contour in &g.contours {
                    let mut pts = vec![];
                    for s in contour {
                        let p = s.tessellate(pcx.pixel_size.max(1e-4));
                        let skip = usize::from(!pts.is_empty());
                        pts.extend(p.into_iter().skip(skip));
                    }
                    out.line(pts, role, false);
                }
            }
        }
    }
    fn options_ui(&mut self, ui: &mut egui::Ui, cx: &mut ToolCx) -> bool {
        let mut ch = false;
        ui.label("Text (Shift+Enter: new line)");
        let r = ui.add(egui::TextEdit::multiline(&mut self.text).desired_rows(2).desired_width(f32::INFINITY));
        if self.focus {
            r.request_focus();
            self.focus = false;
        }
        ch |= r.changed();
        let valid = parse_length(&self.height, cx.units, cx.vars).map(|_| ());
        ch |= option_field(ui, "Height (cap)", &mut self.height, valid);
        ui.horizontal(|ui| {
            ui.label("Font");
            ch |= font_combo(ui, "text_tool_font", &mut self.font);
        });
        ui.horizontal(|ui| {
            ch |= ui.checkbox(&mut self.bold, "Bold").changed();
            ch |= ui.checkbox(&mut self.italic, "Italic").changed();
        });
        ch |= align_row(ui, &mut self.halign, &mut self.valign);
        ch
    }
}
