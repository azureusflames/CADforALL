//! Vector icons drawn with the egui painter (no external assets).

mod draw_feature;
mod draw_file;
mod draw_inspect;
mod draw_mech;
mod draw_misc;
mod draw_parts;
mod draw_sketch;
mod draw_text;
mod draw_view;
pub mod pen;

use egui::{Color32, Painter, Rect};
pub use pen::Pen;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Icon {
    // file / edit
    New, Open, Save, SaveAs, Import, Export, Close, Quit, Undo, Redo, Delete, Select, Rename, Check,
    // view
    ViewFront, ViewBack, ViewLeft, ViewRight, ViewTop, ViewBottom, ViewIso, NormalTo, ZoomFit, ZoomIn,
    ZoomOut, Projection, Grid, Plane, Edge, Tree, Properties, Log, Toolbar, StatusBar, Tabs, Layout,
    // documents
    PartStudio, Assembly, Drawing,
    // sketch
    Sketch, Line, Rectangle, CenterRectangle, Circle, Arc, TangentArc, Spline, Point, Slot, Polygon,
    Construction, Trim, Extend, Offset, Mirror, Project, Dimension,
    // constraints
    Coincident, Horizontal, Vertical, Parallel, Perpendicular, Tangent, Equal, Midpoint, Concentric,
    Symmetric, Fix,
    // features
    Extrude, Revolve, Sweep, Loft, Fillet, Chamfer, Shell, Hole, Draft, LinearPattern, CircularPattern,
    Boolean, Split, Gear, Thread,
    // standard parts / fits
    StandardPart, Fit,
    // tools / misc
    Measure, Mass, Settings, Info, Warning, Error, Folder, Feature, Origin, Body, Eye, EyeOff,
    Suppressed, Plus, Rollback, Flip, Cursor,
    // inspection
    SectionView, PrintCheck,
    // sketch text / image underlay
    Text, Image,
}

/// Paint `icon` into `rect`. `accent` is used for highlighted parts of the glyph.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32, accent: Color32) {
    let width = (rect.width() / 14.0).clamp(1.2, 3.0);
    let pen = Pen { painter, rect: rect.shrink(rect.width() * 0.06), color, accent, width };
    let _ = draw_file::draw(&pen, icon)
        || draw_view::draw(&pen, icon)
        || draw_sketch::draw(&pen, icon)
        || draw_feature::draw(&pen, icon)
        || draw_mech::draw(&pen, icon)
        || draw_misc::draw(&pen, icon)
        || draw_inspect::draw(&pen, icon)
        || draw_text::draw(&pen, icon)
        || draw_parts::draw(&pen, icon)
        || {
            pen.closed(&[(0.2, 0.2), (0.8, 0.2), (0.8, 0.8), (0.2, 0.8)]);
            true
        };
}

/// Allocate a square of `size` in `ui` and paint the icon there.
pub fn icon_ui(ui: &mut egui::Ui, icon: Icon, size: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let v = ui.visuals();
    paint(ui.painter(), rect, icon, v.text_color(), v.selection.bg_fill);
    resp
}
