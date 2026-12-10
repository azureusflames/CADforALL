//! Interactive decorations of the sketch being edited: selection/hover state,
//! tool previews, inference (snap) glyphs, alignment lines, constraint glyphs
//! and transient labels. Produced by `sketch_mode::SketchEditor::overlay`,
//! drawn by `render::geometry::sketch_decor` (3D lines) and
//! `render::sketch_decor` (screen-space glyphs/text).

use crate::icons::Icon;
use cad_core::DVec2;

/// Colour role of a decoration line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DecorRole {
    /// Geometry the active tool would create.
    #[default]
    Preview,
    /// Construction geometry the active tool would create.
    PreviewConstruction,
    /// Inference / alignment guide (usually dashed).
    Inference,
    /// Box-selection rectangle.
    BoxSelect,
    /// Extra emphasis (e.g. the piece trim would remove).
    Warning,
}

/// A polyline in sketch-plane coordinates.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct DecorLine {
    pub points: Vec<DVec2>,
    pub role: DecorRole,
    pub dashed: bool,
}

/// What the cursor snapped to (mirrors the sketcher's inference kinds).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapGlyphKind {
    Endpoint,
    Midpoint,
    Center,
    Intersection,
    OnCurve,
    Horizontal,
    Vertical,
    Perpendicular,
    Tangent,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapGlyph {
    pub pos: DVec2,
    pub kind: SnapGlyphKind,
}

/// Interaction state of a constraint glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GlyphState {
    #[default]
    Normal,
    Hovered,
    Selected,
    /// Part of an over-constrained (conflicting) set.
    Conflict,
}

/// Small constraint icon drawn next to a constrained entity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConstraintGlyph {
    /// Constraint id.
    pub id: u64,
    pub pos: DVec2,
    pub icon: Icon,
    pub state: GlyphState,
}

/// Free text in the sketch plane (e.g. live length while drawing).
#[derive(Clone, Debug, PartialEq)]
pub struct DecorLabel {
    pub pos: DVec2,
    pub text: String,
}

/// All interactive decorations of a [`super::SketchOverlay`].
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SketchDecor {
    /// Selected entity ids.
    pub selected: Vec<u64>,
    pub hovered: Option<u64>,
    /// Entities emphasised because a hovered/selected constraint references them.
    pub related: Vec<u64>,
    pub selected_dimensions: Vec<u64>,
    pub hovered_dimension: Option<u64>,
    /// Dimension whose value is being typed (its text is drawn as an input field).
    pub editing_dimension: Option<u64>,
    pub lines: Vec<DecorLine>,
    pub snaps: Vec<SnapGlyph>,
    pub glyphs: Vec<ConstraintGlyph>,
    pub labels: Vec<DecorLabel>,
}

impl SketchDecor {
    pub fn is_empty(&self) -> bool {
        *self == SketchDecor::default()
    }
}
