//! wgpu rendering of the 3D viewport via an egui paint callback.
//!
//! `prepare` renders the scene offscreen (own MSAA + depth targets), `paint`
//! blits the resolved image into egui's render pass.

pub mod buffers;
pub mod callback;
pub mod extra;
pub mod frame;
pub mod pipelines;
pub mod renderer;
pub mod targets;
pub mod types;
pub mod underlay;

pub use callback::ViewportCallback;
pub use frame::{DynamicGeometry, StaticGeometry, ViewportFrame};
pub use renderer::ViewportRenderer;
