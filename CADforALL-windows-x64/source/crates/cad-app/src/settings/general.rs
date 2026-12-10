//! General application behaviour settings.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StartupBehavior {
    NewDocument,
    ReopenLast,
    DemoScene,
}

impl StartupBehavior {
    pub const ALL: [StartupBehavior; 3] = [Self::NewDocument, Self::ReopenLast, Self::DemoScene];
    pub fn label(self) -> &'static str {
        match self {
            Self::NewDocument => "Start with a new document",
            Self::ReopenLast => "Reopen the last document",
            Self::DemoScene => "Show the demo part",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralSettings {
    pub startup: StartupBehavior,
    /// Minutes between autosaves; 0 disables autosave.
    pub autosave_minutes: u32,
    pub undo_depth: u32,
    pub recent_files_count: u32,
    pub confirm_on_close: bool,
    pub show_tooltips: bool,
    pub toast_seconds: f32,
    /// Most recently opened / saved documents (newest first).
    pub recent_files: Vec<std::path::PathBuf>,
    /// Linux only: windowing backend used at startup (takes effect after restart).
    #[serde(default)]
    pub display_backend: DisplayBackend,
    /// When true, panes can't be dragged to another dock position or resized.
    pub lock_panes: bool,
    /// Allow local AI agents to drive the open document over a 127.0.0.1-only,
    /// token-protected link (see `crate::automation`). Off by default.
    pub ai_control: bool,
    /// TCP port of the local AI link (127.0.0.1 only).
    pub ai_port: u16,
}

/// Linux windowing system choice (Windows ignores this).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DisplayBackend {
    /// Wayland when available, otherwise X11.
    #[default]
    Auto,
    Wayland,
    /// X11 / XWayland — workaround for compositor scaling bugs.
    X11,
}

impl DisplayBackend {
    pub const ALL: [DisplayBackend; 3] = [Self::Auto, Self::Wayland, Self::X11];
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Automatic",
            Self::Wayland => "Wayland",
            Self::X11 => "X11 (XWayland)",
        }
    }
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            startup: StartupBehavior::DemoScene,
            autosave_minutes: 5,
            undo_depth: 200,
            recent_files_count: 10,
            confirm_on_close: true,
            show_tooltips: true,
            toast_seconds: 4.0,
            recent_files: Vec::new(),
            display_backend: DisplayBackend::Auto,
            lock_panes: false,
            ai_control: false,
            ai_port: cad_automation::live::DEFAULT_PORT,
        }
    }
}

/// Mesh export defaults (ADR-025). The model resolution itself is a
/// document property (Tools → Model resolution…).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportSettings {
    /// Preselected quality in the STL/OBJ/3MF/glTF export dialog.
    pub default_quality: cad_model::ExportQuality,
}
