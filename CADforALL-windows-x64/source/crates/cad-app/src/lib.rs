//! CADforALL GUI library (used by the `cadforall` binary).
//!
//! Module map:
//! * [`app`] — application shell, per-frame UI, central command dispatcher
//! * [`backend`] — **integration trait** the model layer implements ([`backend::Backend`])
//! * [`commands`] — [`commands::AppCommand`] and notifications
//! * [`input`] — actions, keyboard shortcuts, mouse bindings
//! * [`render`] — camera, wgpu viewport renderer, CPU picking, view cube
//! * [`scene`] — **renderer data contract** ([`scene::RenderScene`], [`scene::PickResult`])
//! * [`settings`] — persisted user settings
//! * [`sketch_mode`] — interactive 2D sketch editor component ([`sketch_mode::SketchEditor`])
//! * [`theme`] — themes and egui style construction
//! * [`icons`] — vector icons
//! * [`assembly_ui`] — assembly editor component (hosted by the model backend)
//! * [`drawing_ui`] — 2D drawing editor component (hosted by the model backend)
//! * [`ui`] — panes, bars, widgets (tree, feature dialogs), settings window
//! * [`automation`] — opt-in local AI control (live link to `cad-automation`)

pub mod app;
pub mod automation;
pub mod backend_select;
pub mod assembly_ui;
pub mod backend;
pub mod commands;
pub mod drawing_ui;
pub mod gpu_setup;
pub mod icons;
pub mod input;
pub mod parts_ui;
pub mod render;
pub mod scene;
pub mod settings;
pub mod sketch_mode;
pub mod theme;
pub mod ui;
