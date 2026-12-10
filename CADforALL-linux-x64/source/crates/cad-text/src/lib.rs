//! cad-text: fonts and text outlines for CADforALL sketches (ADR-031).
//!
//! * [`font`] — the bundled Liberation families (SIL OFL 1.1, `assets/fonts/`),
//!   installed system fonts by file path, a process-wide cache of parsed font data,
//!   and a system font scanner for pickers.
//! * [`outline`] — glyph outlines (TrueType quadratic / CFF cubic Béziers) converted
//!   exactly into [`cad_geom::Curve2`] lines and Bézier B-splines, with degenerate
//!   pieces removed below a tolerance.
//! * [`layout`] — line layout (advance widths, kerning, letter spacing, multi-line,
//!   alignment, synthetic italic, rotation) producing closed contours per glyph.
//!
//! Text height is the **cap height** (an "H" is exactly `height` tall). All lengths
//! are millimetres, angles radians. Pure Rust (`ttf-parser`), no network, no C.

pub mod error;
pub mod font;
pub mod layout;
pub mod outline;
pub mod style;

pub use error::TextError;
pub use font::{builtin_families, list_system_fonts, SystemFont, BUILTIN_DEFAULT};
pub use layout::{layout_text, TextGlyph, TextLayout};
pub use style::{HAlign, TextStyle, VAlign};
