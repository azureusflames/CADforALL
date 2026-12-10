//! Glyph outlines → closed [`cad_geom::Curve2`] contours.

mod affine;
mod builder;
mod simplify;

pub use affine::Affine2;
pub use builder::glyph_contours;
pub use simplify::{bezier, contour_signed_area};
