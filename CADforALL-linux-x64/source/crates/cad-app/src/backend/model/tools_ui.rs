//! Measure window (live results for the current selection) and mass
//! properties window (density setting, selected or all parts).

use super::refmap::RefMap;
use super::ModelBackend;
use crate::backend::UiCtx;
use crate::settings::units::UnitSettings;
use cad_model::measure::Measurement;
use cad_model::Selection;
use egui::RichText;

pub struct ToolWindows {
    pub measure_open: bool,
    pub mass_open: bool,
    pub resolution_open: bool,
    /// Edited model resolution (None = take the document's when opened).
    pub resolution_edit: Option<cad_model::ModelResolution>,
    /// Density in g/cm³.
    pub density: f64,
}

impl Default for ToolWindows {
    fn default() -> Self {
        ToolWindows { measure_open: false, mass_open: false, resolution_open: false, resolution_edit: None, density: 7.85 }
    }
}

/// Measurement as (label, value) rows in display units.
pub fn measure_rows(m: &Measurement, u: &UnitSettings) -> Vec<(String, String)> {
    let mut r = Vec::new();
    let len = |v: f64| u.fmt_length(v);
    if let Some(d) = m.distance {
        r.push(("Distance".into(), len(d)));
    }
    if let Some((a, b)) = m.points {
        let d = b - a;
        r.push(("ΔX / ΔY / ΔZ".into(), format!("{} / {} / {}", len(d.x), len(d.y), len(d.z))));
    }
    if let Some(a) = m.angle {
        r.push(("Angle".into(), u.fmt_angle(a)));
    }
    if let Some(l) = m.length {
        r.push(("Length".into(), len(l)));
    }
    if let Some(rad) = m.radius {
        r.push(("Radius".into(), len(rad)));
        r.push(("Diameter".into(), len(rad * 2.0)));
    }
    let f = u.length.from_internal(1.0);
    if let Some(a) = m.area {
        r.push(("Area".into(), format!("{:.*} {}²", u.length_decimals, a * f * f, u.length.suffix())));
    }
    if let Some(v) = m.volume {
        r.push(("Volume".into(), format!("{:.*} {}³", u.length_decimals, v * f * f * f, u.length.suffix())));
    }
    if let Some(c) = m.center_of_mass {
        r.push(("Centroid".into(), format!("{}, {}, {}", len(c.x), len(c.y), len(c.z))));
    }
    r
}

/// Mass properties rows for parts (`density` in g/cm³ → mass in g).
pub fn mass_rows(bodies: &[&cad_model::regen::Body], density: f64, u: &UnitSettings) -> Vec<(String, String)> {
    let rho = density / 1000.0; // g/mm³
    let (mut vol, mut area, mut mass, mut c) = (0.0, 0.0, 0.0, cad_core::DVec3::ZERO);
    let mut inertia = cad_core::DMat3::ZERO;
    let props: Vec<_> = bodies.iter().map(|b| cad_kernel::mass_properties(&b.solid, rho)).collect();
    for p in &props {
        vol += p.volume;
        area += p.area;
        mass += p.mass;
        c += p.centroid * p.mass;
    }
    if mass.abs() > 1e-300 {
        c /= mass;
    }
    // parallel-axis theorem to the combined centroid
    for p in &props {
        let d = p.centroid - c;
        let shift = (cad_core::DMat3::IDENTITY * d.length_squared() - cad_core::DMat3::from_cols(d * d.x, d * d.y, d * d.z)) * p.mass;
        inertia += p.inertia + shift;
    }
    let f = u.length.from_internal(1.0);
    let s = u.length.suffix();
    let n = u.length_decimals;
    let mut r = vec![
        ("Parts".into(), bodies.len().to_string()),
        ("Volume".into(), format!("{:.n$} {s}³", vol * f * f * f)),
        ("Surface area".into(), format!("{:.n$} {s}²", area * f * f)),
        ("Mass".into(), format!("{mass:.3} g")),
        ("Centroid".into(), format!("{}, {}, {}", u.fmt_length(c.x), u.fmt_length(c.y), u.fmt_length(c.z))),
    ];
    for (i, axis) in ["X", "Y", "Z"].iter().enumerate() {
        let col = inertia.col(i);
        r.push((format!("Inertia I{axis}·"), format!("{:.3} / {:.3} / {:.3} g·mm²", col.x, col.y, col.z)));
    }
    r
}

fn table(ui: &mut egui::Ui, id: &str, rows: &[(String, String)]) {
    egui::Grid::new(id).num_columns(2).striped(true).show(ui, |ui| {
        for (k, v) in rows {
            ui.label(RichText::new(k).strong());
            ui.label(RichText::new(v).monospace());
            ui.end_row();
        }
    });
}

impl ModelBackend {
    fn selection_refs(&self, sel: &[crate::scene::SceneRef]) -> Vec<Selection> {
        let map = RefMap::new(self.base_state(), &self.cache);
        sel.iter().filter_map(|r| map.to_model(r)).collect()
    }

    pub(crate) fn tool_windows(&mut self, ctx: &egui::Context, u: &mut UiCtx) {
        let units = &u.settings.units;
        if self.tools.measure_open {
            let sel = self.selection_refs(u.selection);
            let m = cad_model::measure::measure(self.base_state(), &sel);
            let rows = measure_rows(&m, units);
            let mut open = true;
            egui::Window::new("Measure").open(&mut open).resizable(false).default_width(280.0).show(ctx, |ui| {
                if sel.is_empty() {
                    ui.label("Select faces, edges, vertices, parts or planes (Shift-click for two).");
                } else if rows.is_empty() {
                    ui.label(format!("{} item(s) selected: nothing measurable", sel.len()));
                } else {
                    table(ui, "measure_grid", &rows);
                }
            });
            self.tools.measure_open = open;
        }
        if self.tools.mass_open {
            let sel = self.selection_refs(u.selection);
            let ids: Vec<_> = sel.iter().filter_map(RefMap::body_of).collect();
            let state = self.base_state();
            let bodies: Vec<_> = state.bodies.iter().filter(|b| ids.is_empty() || ids.contains(&b.id)).collect();
            let rows = mass_rows(&bodies, self.tools.density, units);
            let mut open = true;
            let mut density = self.tools.density;
            egui::Window::new("Mass properties").open(&mut open).resizable(false).default_width(340.0).show(ctx, |ui| {
                ui.label(if ids.is_empty() { "All parts" } else { "Selected parts" });
                ui.horizontal(|ui| {
                    ui.label("Density");
                    ui.add(egui::DragValue::new(&mut density).speed(0.01).range(0.0001..=100.0).suffix(" g/cm³"));
                });
                ui.separator();
                table(ui, "mass_grid", &rows);
            });
            self.tools.density = density;
            self.tools.mass_open = open;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_model::feature::{PrimitiveFeature, PrimitiveShape};
    use cad_model::{Expr, FeatureKind, PlaneRef};

    #[test]
    fn cube_mass_properties() {
        let mut s = cad_model::Session::default();
        let st = s.doc.studios[0].id;
        let e = || Expr::new("10 mm");
        s.add_feature(st, FeatureKind::Primitive(PrimitiveFeature { shape: PrimitiveShape::Box { x: e(), y: e(), z: e() }, plane: PlaneRef::Top, op: Default::default() }), None);
        let res = s.result(st).unwrap();
        let bodies: Vec<_> = res.bodies.iter().collect();
        let rows = mass_rows(&bodies, 1.0, &UnitSettings::default());
        let mass = &rows.iter().find(|r| r.0 == "Mass").unwrap().1;
        assert_eq!(mass, "1.000 g", "1 cm³ at 1 g/cm³");
    }
}
