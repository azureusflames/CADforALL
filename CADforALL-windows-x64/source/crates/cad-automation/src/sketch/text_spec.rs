//! `{"text": {...}}` sketch entity spec (ADR-031).

use super::spec::Created;
use crate::protocol::args::{Qty, P2};
use crate::protocol::{CmdError, CmdResult};
use cad_core::DVec2;
use cad_sketch::{Geometry, HAlign, Sketch, SketchText, VAlign};
use serde::Deserialize;

/// Text laid out at an anchor point. Height = cap height ("H" height).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextSpec {
    /// The string; `\n` starts a new line.
    #[serde(alias = "string")]
    pub text: String,
    /// Anchor point (sketch coordinates).
    #[serde(alias = "at", alias = "anchor")]
    pub position: P2,
    /// Cap height: number (document units) or expression ("8 mm", "#h").
    pub height: Qty,
    /// "Liberation Sans" (default) / "Liberation Serif" / "Liberation Mono" or a font file path.
    pub font: Option<String>,
    /// Degrees CCW from sketch +x.
    #[serde(default)]
    pub rotation: f64,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    /// "left" (default) | "center" | "right".
    pub align: Option<String>,
    /// "baseline" (default) | "middle" | "top".
    pub valign: Option<String>,
    /// Extra letter spacing (document units).
    #[serde(default)]
    pub spacing: f64,
}

fn halign(s: Option<&str>) -> CmdResult<HAlign> {
    Ok(match s.map(|x| x.trim().to_ascii_lowercase()).as_deref() {
        None | Some("left") => HAlign::Left,
        Some("center") | Some("centre") => HAlign::Center,
        Some("right") => HAlign::Right,
        Some(o) => return Err(CmdError::invalid(format!("unknown text align \"{o}\" (left, center, right)"))),
    })
}

fn valign(s: Option<&str>) -> CmdResult<VAlign> {
    Ok(match s.map(|x| x.trim().to_ascii_lowercase()).as_deref() {
        None | Some("baseline") => VAlign::Baseline,
        Some("middle") | Some("center") | Some("centre") => VAlign::Middle,
        Some("top") => VAlign::Top,
        Some(o) => return Err(CmdError::invalid(format!("unknown text valign \"{o}\" (baseline, middle, top)"))),
    })
}

impl TextSpec {
    /// Add the text; a string height becomes `height_expr` (evaluated with the
    /// sketch's other dimensions).
    pub fn build(&self, sk: &mut Sketch, p: &dyn Fn(P2) -> DVec2, k: f64) -> CmdResult<Created> {
        if self.text.trim().is_empty() {
            return Err(CmdError::invalid("text is empty"));
        }
        let (height, expr) = match &self.height {
            Qty::Num(v) if *v > 0.0 => (v * k, String::new()),
            Qty::Num(_) => return Err(CmdError::invalid("text height must be positive")),
            Qty::Text(s) => (5.0, s.trim().to_string()),
        };
        let anchor = sk.add_point(p(self.position));
        let mut t = SketchText::new(anchor, self.text.clone(), height);
        t.height_expr = expr;
        if let Some(f) = &self.font {
            t.font = f.clone();
        }
        t.rotation = self.rotation.to_radians();
        t.bold = self.bold;
        t.italic = self.italic;
        t.halign = halign(self.align.as_deref())?;
        t.valign = valign(self.valign.as_deref())?;
        t.spacing = self.spacing * k;
        if t.expr_free_layout_error().is_some() {
            return Err(CmdError::invalid(format!("cannot use font \"{}\"", t.font))
                .with_hint("builtin fonts: Liberation Sans, Liberation Serif, Liberation Mono; or an absolute .ttf/.otf path"));
        }
        let id = sk.add_entity(Geometry::Text(t));
        Ok(Created { kind: "text", main: id, parts: vec![("anchor".into(), anchor)], curves: vec![id] })
    }
}

trait LayoutCheck {
    fn expr_free_layout_error(&self) -> Option<String>;
}

impl LayoutCheck for SketchText {
    /// Font problems (height errors are left to expression evaluation).
    fn expr_free_layout_error(&self) -> Option<String> {
        let mut probe = self.clone();
        probe.height = 1.0;
        probe.layout(DVec2::ZERO).err().map(|e| e.to_string())
    }
}
