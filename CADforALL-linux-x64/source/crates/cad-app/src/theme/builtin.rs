//! Built-in "Dark" and "Light" themes.

use super::*;

const fn c(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}
const fn ca(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(
        ((r as u16 * a as u16) / 255) as u8,
        ((g as u16 * a as u16) / 255) as u8,
        ((b as u16 * a as u16) / 255) as u8,
        a,
    )
}

pub const DARK_NAME: &str = "Dark";
pub const LIGHT_NAME: &str = "Light";

pub fn builtins() -> Vec<Theme> {
    vec![dark(), light()]
}

pub fn is_builtin(name: &str) -> bool {
    name == DARK_NAME || name == LIGHT_NAME
}

pub fn dark() -> Theme {
    Theme {
        name: DARK_NAME.into(),
        dark: true,
        corner_radius: 4.0,
        button_stroke_width: 1.0,
        ui: UiColors {
            panel_bg: c(37, 39, 43),
            window_bg: c(44, 47, 52),
            extreme_bg: c(24, 25, 28),
            faint_bg: c(48, 51, 56),
            text: c(225, 228, 232),
            text_weak: c(160, 165, 172),
            accent: c(64, 140, 230),
            button_fill: c(62, 66, 74),
            button_hover: c(78, 84, 95),
            button_active: c(46, 104, 176),
            button_stroke: c(98, 104, 116),
            button_text: c(235, 238, 242),
            border: c(70, 74, 82),
            selection_bg: c(40, 92, 160),
            tab_active: c(58, 62, 70),
            tab_inactive: c(37, 39, 43),
            tooltip_bg: c(30, 32, 36),
            warning: c(240, 180, 60),
            error: c(240, 85, 80),
            success: c(90, 200, 120),
            info: c(100, 170, 240),
            hyperlink: c(110, 170, 250),
        },
        viewport: ViewportColors {
            bg_top: c(70, 76, 88),
            bg_bottom: c(28, 30, 34),
            face: c(160, 172, 190),
            edge: c(20, 22, 26),
            vertex: c(20, 22, 26),
            silhouette: c(10, 10, 12),
            selection: c(255, 160, 40),
            preselection: c(110, 200, 255),
            plane_fill: ca(120, 170, 230, 40),
            plane_border: c(120, 170, 230),
            grid_major: ca(150, 155, 165, 110),
            grid_minor: ca(120, 125, 135, 50),
            axis_x: c(230, 70, 70),
            axis_y: c(90, 200, 90),
            axis_z: c(80, 130, 240),
            view_cube_face: ca(90, 96, 108, 220),
            view_cube_text: c(235, 238, 242),
            view_cube_hover: c(64, 140, 230),
            section_cap: c(196, 120, 70),
            section_hatch: c(92, 48, 24),
        },
        sketch: SketchColors {
            under_constrained: c(90, 170, 255),
            fully_constrained: c(230, 230, 235),
            over_constrained: c(240, 80, 80),
            construction: c(200, 140, 60),
            dimension: c(120, 230, 160),
            point: c(250, 250, 250),
            region_fill: ca(90, 170, 255, 50),
        },
    }
}

pub fn light() -> Theme {
    Theme {
        name: LIGHT_NAME.into(),
        dark: false,
        corner_radius: 4.0,
        button_stroke_width: 1.0,
        ui: UiColors {
            panel_bg: c(242, 243, 245),
            window_bg: c(250, 250, 252),
            extreme_bg: c(255, 255, 255),
            faint_bg: c(232, 234, 238),
            text: c(30, 32, 36),
            text_weak: c(100, 105, 112),
            accent: c(30, 110, 210),
            button_fill: c(224, 227, 233),
            button_hover: c(208, 214, 224),
            button_active: c(160, 196, 240),
            button_stroke: c(150, 156, 168),
            button_text: c(25, 27, 30),
            border: c(196, 200, 208),
            selection_bg: c(170, 205, 245),
            tab_active: c(255, 255, 255),
            tab_inactive: c(228, 230, 234),
            tooltip_bg: c(255, 255, 240),
            warning: c(190, 120, 0),
            error: c(200, 40, 40),
            success: c(30, 140, 60),
            info: c(30, 110, 210),
            hyperlink: c(20, 90, 200),
        },
        viewport: ViewportColors {
            bg_top: c(250, 251, 253),
            bg_bottom: c(205, 212, 224),
            face: c(170, 182, 200),
            edge: c(30, 32, 36),
            vertex: c(30, 32, 36),
            silhouette: c(20, 20, 24),
            selection: c(240, 130, 0),
            preselection: c(0, 150, 230),
            plane_fill: ca(60, 120, 200, 35),
            plane_border: c(60, 120, 200),
            grid_major: ca(110, 115, 125, 110),
            grid_minor: ca(140, 145, 155, 50),
            axis_x: c(210, 40, 40),
            axis_y: c(40, 160, 40),
            axis_z: c(40, 90, 220),
            view_cube_face: ca(225, 230, 238, 230),
            view_cube_text: c(30, 32, 36),
            view_cube_hover: c(120, 175, 240),
            section_cap: c(214, 140, 86),
            section_hatch: c(110, 60, 30),
        },
        sketch: SketchColors {
            under_constrained: c(0, 100, 220),
            fully_constrained: c(20, 20, 24),
            over_constrained: c(220, 30, 30),
            construction: c(190, 110, 20),
            dimension: c(0, 130, 60),
            point: c(20, 20, 24),
            region_fill: ca(0, 100, 220, 40),
        },
    }
}
