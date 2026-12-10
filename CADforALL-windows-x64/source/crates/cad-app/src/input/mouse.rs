//! Configurable mouse navigation bindings.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

impl MouseButton {
    pub const ALL: [MouseButton; 3] = [Self::Left, Self::Middle, Self::Right];
    pub fn to_egui(self) -> egui::PointerButton {
        match self {
            Self::Left => egui::PointerButton::Primary,
            Self::Middle => egui::PointerButton::Middle,
            Self::Right => egui::PointerButton::Secondary,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "Left button",
            Self::Middle => "Middle button",
            Self::Right => "Right button",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModifierReq {
    None,
    Shift,
    Ctrl,
    Alt,
}

impl ModifierReq {
    pub const ALL: [ModifierReq; 4] = [Self::None, Self::Shift, Self::Ctrl, Self::Alt];
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "no modifier",
            Self::Shift => "Shift",
            Self::Ctrl => "Ctrl",
            Self::Alt => "Alt",
        }
    }
    pub fn satisfied(self, m: egui::Modifiers) -> bool {
        match self {
            Self::None => !m.shift && !m.command && !m.ctrl && !m.alt,
            Self::Shift => m.shift,
            Self::Ctrl => m.command || m.ctrl,
            Self::Alt => m.alt,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MouseBinding {
    pub button: MouseButton,
    pub modifier: ModifierReq,
}

impl MouseBinding {
    pub fn label(&self) -> String {
        match self.modifier {
            ModifierReq::None => self.button.label().to_owned(),
            m => format!("{} + {}", m.label(), self.button.label()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrbitStyle {
    /// Z stays up (turntable).
    Turntable,
    /// Free rotation.
    Trackball,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MouseSettings {
    pub orbit: MouseBinding,
    pub pan: MouseBinding,
    /// Secondary pan binding.
    pub pan_alt: MouseBinding,
    /// Drag to zoom.
    pub zoom_drag: MouseBinding,
    pub orbit_style: OrbitStyle,
    pub orbit_speed: f32,
    pub invert_orbit_x: bool,
    pub invert_orbit_y: bool,
    pub pan_speed: f32,
    pub zoom_speed: f32,
    /// Wheel forward zooms out instead of in.
    pub invert_zoom: bool,
    pub zoom_to_cursor: bool,
    pub orbit_around_cursor: bool,
    /// Pick tolerance for edges/vertices in points.
    pub pick_tolerance: f32,
    pub view_animation_ms: u32,
}

impl Default for MouseSettings {
    fn default() -> Self {
        Self {
            orbit: MouseBinding { button: MouseButton::Right, modifier: ModifierReq::None },
            pan: MouseBinding { button: MouseButton::Middle, modifier: ModifierReq::None },
            pan_alt: MouseBinding { button: MouseButton::Right, modifier: ModifierReq::Ctrl },
            zoom_drag: MouseBinding { button: MouseButton::Middle, modifier: ModifierReq::Shift },
            orbit_style: OrbitStyle::Turntable,
            orbit_speed: 1.0,
            invert_orbit_x: false,
            invert_orbit_y: false,
            pan_speed: 1.0,
            zoom_speed: 1.0,
            invert_zoom: false,
            zoom_to_cursor: true,
            orbit_around_cursor: true,
            pick_tolerance: 6.0,
            view_animation_ms: 350,
        }
    }
}
