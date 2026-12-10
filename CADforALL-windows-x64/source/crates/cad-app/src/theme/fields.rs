//! Enumerates every editable colour of a theme (used by the theme editor).

use super::Theme;
use egui::Color32;

pub struct ColorField<'a> {
    pub group: &'static str,
    pub label: &'static str,
    pub color: &'a mut Color32,
}

macro_rules! fields {
    ($out:ident, $group:literal, $s:expr, { $($f:ident : $l:literal),* $(,)? }) => {
        $( $out.push(ColorField { group: $group, label: $l, color: &mut $s.$f }); )*
    };
}

/// All colours of `t`, grouped, in display order.
pub fn color_fields(t: &mut Theme) -> Vec<ColorField<'_>> {
    let mut v = Vec::with_capacity(64);
    let Theme { ui, viewport, sketch, .. } = t;
    fields!(v, "Interface", ui, {
        panel_bg: "Panel background", window_bg: "Window background", extreme_bg: "Input background",
        faint_bg: "Striped rows", text: "Text", text_weak: "Weak text", accent: "Accent",
        button_fill: "Button fill", button_hover: "Button hover", button_active: "Button pressed",
        button_stroke: "Button border", button_text: "Button text", border: "Borders",
        selection_bg: "Selection background", tab_active: "Active tab", tab_inactive: "Inactive tab",
        tooltip_bg: "Tooltip background", warning: "Warning", error: "Error", success: "Success",
        info: "Info", hyperlink: "Hyperlink",
    });
    fields!(v, "Viewport", viewport, {
        bg_top: "Background top", bg_bottom: "Background bottom", face: "Faces", edge: "Edges",
        vertex: "Vertices", silhouette: "Silhouette", selection: "Selection", preselection: "Pre-selection (hover)",
        plane_fill: "Plane fill", plane_border: "Plane border", grid_major: "Grid major", grid_minor: "Grid minor",
        axis_x: "X axis", axis_y: "Y axis", axis_z: "Z axis", view_cube_face: "View cube face",
        view_cube_text: "View cube text", view_cube_hover: "View cube hover",
        section_cap: "Section cap", section_hatch: "Section hatch",
    });
    fields!(v, "Sketch", sketch, {
        under_constrained: "Under-constrained", fully_constrained: "Fully constrained",
        over_constrained: "Over-constrained", construction: "Construction", dimension: "Dimensions",
        point: "Points", region_fill: "Region fill",
    });
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing_through_fields_changes_theme() {
        let mut t = Theme::default();
        for f in color_fields(&mut t) {
            *f.color = Color32::RED;
        }
        assert_eq!(t.ui.accent, Color32::RED);
        assert_eq!(t.sketch.region_fill, Color32::RED);
    }
}
