//! 3D viewport rendering: camera, geometry building, GPU, picking, overlays.

pub mod camera;
pub mod geometry;
pub mod gpu;
pub mod analysis_legend;
pub mod overlay;
pub mod section;
pub mod pick;
pub mod sketch_decor;
pub mod uniforms;
pub mod view_cube;
pub mod viewport;

pub use viewport::Viewport3d;
