//! Linear and circular sketch patterns: click entities to add/remove them
//! (or start with a selection); circular patterns first ask for the centre.
//! Enter (or Apply in the options) creates the copies.

use super::{option_field, preview_by_clone, Preview, PreviewCx, Tool, ToolCx, ToolKind};
use crate::sketch_mode::cursor::Cursor;
use crate::sketch_mode::dim_value::{parse_angle, parse_length};
use crate::sketch_mode::infer::InferRequest;
use crate::sketch_mode::selection::Selection;
use crate::scene::DecorRole;
use cad_core::DVec2;
use cad_sketch::{ops, Sketch};

pub struct PatternTool {
    circular: bool,
    items: Vec<u64>,
    center: Option<DVec2>,
    count: usize,
    count_text: String,
    /// Linear: step x / y. Circular: total angle (first entry).
    a_text: String,
    b_text: String,
    step: DVec2,
    angle: f64,
}

impl PatternTool {
    pub fn new(circular: bool, sel: &Selection) -> Self {
        PatternTool {
            circular,
            items: sel.entities.clone(),
            center: None,
            count: 3,
            count_text: "3".into(),
            a_text: if circular { "360 deg".into() } else { "10".into() },
            b_text: "0".into(),
            step: DVec2::new(10.0, 0.0),
            angle: std::f64::consts::TAU,
        }
    }

    fn run(&self, sk: &mut Sketch) -> Vec<Vec<u64>> {
        if self.circular {
            ops::circular_pattern(sk, &self.items, self.center.unwrap_or_default(), self.count, self.angle)
        } else {
            ops::linear_pattern(sk, &self.items, self.step, self.count)
        }
    }

    fn ready(&self) -> bool {
        !self.items.is_empty() && self.count >= 2 && (!self.circular || self.center.is_some())
    }

    fn apply(&mut self, cx: &mut ToolCx) -> bool {
        self.items.retain(|i| cx.sk.entities.contains_key(i));
        if !self.ready() {
            return false;
        }
        let ids: Vec<u64> = self.run(cx.sk).into_iter().flatten().collect();
        cx.flag_all(&ids);
        cx.mark();
        self.items.clear();
        cx.sel.clear();
        true
    }
}

impl Tool for PatternTool {
    fn kind(&self) -> ToolKind {
        if self.circular { ToolKind::CircularPattern } else { ToolKind::LinearPattern }
    }
    fn hint(&self) -> String {
        if self.circular && self.center.is_none() {
            "Click the pattern center".into()
        } else {
            "Click entities to pattern; Enter applies".into()
        }
    }
    fn inference(&self) -> Option<InferRequest> {
        (self.circular && self.center.is_none()).then(InferRequest::default)
    }
    fn click(&mut self, _cx: &mut ToolCx, c: &Cursor) {
        if self.circular && self.center.is_none() {
            self.center = Some(c.pos);
            return;
        }
        if let Some(e) = c.entity() {
            if let Some(i) = self.items.iter().position(|x| *x == e) {
                self.items.remove(i);
            } else {
                self.items.push(e);
            }
        }
    }
    fn preview(&self, sk: &Sketch, _c: &Cursor, p: &PreviewCx, out: &mut Preview) {
        if let Some(ctr) = self.center {
            let s = p.pixel_size * 5.0;
            out.line(vec![ctr - DVec2::X * s, ctr + DVec2::X * s], DecorRole::Inference, false);
            out.line(vec![ctr - DVec2::Y * s, ctr + DVec2::Y * s], DecorRole::Inference, false);
        }
        if self.ready() {
            preview_by_clone(sk, p.construction, p.pixel_size, out, |s| self.run(s));
        }
    }
    fn finish(&mut self, cx: &mut ToolCx) -> bool {
        self.apply(cx)
    }
    fn escape(&mut self, _cx: &mut ToolCx) -> bool {
        self.center = None;
        !std::mem::take(&mut self.items).is_empty()
    }
    fn picked(&self) -> Vec<u64> {
        self.items.clone()
    }
    fn options_ui(&mut self, ui: &mut egui::Ui, cx: &mut ToolCx) -> bool {
        let count = self.count_text.trim().parse::<usize>().ok().filter(|n| (2..=500).contains(n));
        let mut changed = option_field(ui, "Instances", &mut self.count_text, count.map(|_| ()).ok_or_else(|| "2 to 500".into()));
        if let Some(n) = self.count_text.trim().parse::<usize>().ok().filter(|n| (2..=500).contains(n)) {
            self.count = n;
        }
        if self.circular {
            let r = parse_angle(&self.a_text, cx.units, cx.vars);
            changed |= option_field(ui, "Total angle", &mut self.a_text, r.map(|_| ()));
            if let Ok(a) = parse_angle(&self.a_text, cx.units, cx.vars) {
                self.angle = a;
            }
            if ui.button("Pick a new center").clicked() {
                self.center = None;
            }
        } else {
            let rx = parse_length(&self.a_text, cx.units, cx.vars);
            changed |= option_field(ui, "Step X", &mut self.a_text, rx.map(|_| ()));
            let ry = parse_length(&self.b_text, cx.units, cx.vars);
            changed |= option_field(ui, "Step Y", &mut self.b_text, ry.map(|_| ()));
            if let (Ok(x), Ok(y)) = (parse_length(&self.a_text, cx.units, cx.vars), parse_length(&self.b_text, cx.units, cx.vars)) {
                self.step = DVec2::new(x, y);
            }
        }
        ui.label(format!("{} entities picked", self.items.len()));
        if ui.add_enabled(self.ready(), egui::Button::new("Apply")).clicked() {
            changed |= self.apply(cx);
        }
        changed
    }
}
