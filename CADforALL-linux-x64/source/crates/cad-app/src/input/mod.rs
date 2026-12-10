//! Keyboard and mouse input: actions, shortcuts, mouse navigation bindings.

pub mod action;
pub mod chord;
pub mod keymap;
pub mod mouse;

pub use action::{Action, ActionContext};
pub use chord::KeyChord;
pub use keymap::KeyMap;
pub use mouse::MouseSettings;
