//! measure / mass_properties / bounding_box.

use crate::engine::{r6, Ctx};
use crate::protocol::args::BodyRef;
use crate::protocol::command::{BodiesArg, MassArgs, Measure};
use crate::protocol::{CmdError, CmdResult};
use crate::select::dir::parse_point;
use crate::select::ids::{is_edge_id, is_face_id};
use cad_core::BBox3;
use cad_model::{BodyId, Selection};
use serde_json::{json, Value};

const TARGET_HINT: &str = "measure targets: a face/edge id, \"body:<id>\" or a body name, a point [x,y,z], {\"face\": selector}, {\"edge\": selector}, {\"body\": ..}, {\"plane\": ..}, {\"axis\": ..}";

impl Ctx<'_> {
    fn measure_targets(&self, v: &Value) -> CmdResult<Vec<Selection>> {
        match v {
            Value::String(s) if is_face_id(s) => Ok(vec![Selection::Face(self.resolve_face_id(s)?)]),
            Value::String(s) if is_edge_id(s) => Ok(vec![Selection::Edge(self.resolve_edge_id(s)?)]),
            Value::String(s) => Ok(vec![Selection::Body(self.body_id(&BodyRef::Name(s.clone()))?)]),
            Value::Number(n) => Ok(vec![Selection::Body(self.body_id(&BodyRef::Id(n.as_u64().unwrap_or(0)))?)]),
            Value::Array(_) => {
                let p = self.p3_mm(parse_point(v)?);
                Ok(vec![Selection::Vertex { body: BodyId(0), point: p.to_array() }])
            }
            Value::Object(o) if o.len() == 1 => {
                let (k, val) = o.iter().next().expect("one");
                match k.as_str() {
                    "face" | "faces" => Ok(self.select_faces(val)?.into_iter().map(Selection::Face).collect()),
                    "edge" | "edges" => Ok(self.select_edges(val)?.into_iter().map(Selection::Edge).collect()),
                    "body" => {
                        let b: BodyRef = serde_json::from_value(val.clone()).map_err(|e| CmdError::bad(e.to_string()))?;
                        Ok(vec![Selection::Body(self.body_id(&b)?)])
                    }
                    "point" => Ok(vec![Selection::Vertex { body: BodyId(0), point: self.p3_mm(parse_point(val)?).to_array() }]),
                    "plane" => Ok(vec![Selection::Plane(self.plane_ref(val)?)]),
                    "axis" => Ok(vec![Selection::Axis(self.axis_spec(val, None)?)]),
                    _ => Err(CmdError::bad(format!("unknown measure target key \"{k}\"")).with_hint(TARGET_HINT)),
                }
            }
            _ => Err(CmdError::bad(format!("invalid measure target {v}")).with_hint(TARGET_HINT)),
        }
    }

    pub fn measure(&mut self, a: Measure) -> CmdResult<Value> {
        let sa = self.measure_targets(&a.a)?;
        let sel = match &a.b {
            None => sa,
            Some(b) => {
                let sb = self.measure_targets(b)?;
                if sa.len() != 1 || sb.len() != 1 {
                    return Err(CmdError::invalid(format!("distance/angle needs one entity on each side (got {} and {})", sa.len(), sb.len()))
                        .with_hint("narrow the selectors so each matches exactly one face/edge"));
                }
                vec![sa[0], sb[0]]
            }
        };
        let m = cad_model::measure::measure(self.state(), &sel);
        let mut v = json!({});
        if let Some(d) = m.distance {
            v["distance"] = json!(self.len(d));
        }
        if let Some((p, q)) = m.points {
            v["closest_points"] = json!([self.pt(p), self.pt(q)]);
            let d = q - p;
            v["delta"] = self.pt(d);
        }
        if let Some(an) = m.angle {
            v["angle_deg"] = json!(r6(an.to_degrees()));
        }
        if let Some(l) = m.length {
            v["length"] = json!(self.len(l));
        }
        if let Some(ar) = m.area {
            v["area"] = json!(self.area(ar));
        }
        if let Some(r) = m.radius {
            v["radius"] = json!(self.len(r));
            v["diameter"] = json!(self.len(2.0 * r));
        }
        if let Some(vol) = m.volume {
            v["volume"] = json!(self.vol(vol));
        }
        if let Some(c) = m.center_of_mass {
            v["center_of_mass"] = self.pt(c);
        }
        Ok(v)
    }

    pub fn mass_properties(&mut self, a: MassArgs) -> CmdResult<Value> {
        let ids = self.bodies_or_all(a.bodies.as_ref())?;
        let density = a.density.unwrap_or(1.0);
        if density <= 0.0 || !density.is_finite() {
            return Err(CmdError::invalid("density must be positive (g/cm³)"));
        }
        let k = self.lu().to_mm();
        let (mut vol, mut mass, mut com) = (0.0, 0.0, cad_core::DVec3::ZERO);
        let mut per = Vec::new();
        for id in &ids {
            let b = self.state().body(*id).expect("resolved");
            // density g/cm³ = 1e-3 g/mm³
            let mp = cad_kernel::mass_properties(&b.solid, density * 1e-3);
            vol += mp.volume;
            mass += mp.mass;
            com += mp.centroid * mp.mass;
            let i = mp.inertia;
            let ik = 1.0 / (k * k);
            per.push(json!({
                "body": id.0,
                "volume": self.vol(mp.volume),
                "area": self.area(mp.area),
                "mass_g": r6(mp.mass),
                "centroid": self.pt(mp.centroid),
                "inertia_about_centroid": [
                    [r6(i.x_axis.x * ik), r6(i.y_axis.x * ik), r6(i.z_axis.x * ik)],
                    [r6(i.x_axis.y * ik), r6(i.y_axis.y * ik), r6(i.z_axis.y * ik)],
                    [r6(i.x_axis.z * ik), r6(i.y_axis.z * ik), r6(i.z_axis.z * ik)],
                ],
            }));
        }
        let unit = self.lu().suffix();
        Ok(json!({
            "density_g_per_cm3": density,
            "total_volume": self.vol(vol),
            "total_mass_g": r6(mass),
            "center_of_mass": if mass > 0.0 { self.pt(com / mass) } else { Value::Null },
            "bodies": per,
            "units": format!("volume {unit}³, area {unit}², mass g, inertia g·{unit}²"),
        }))
    }

    pub fn bounding_box(&mut self, a: BodiesArg) -> CmdResult<Value> {
        let ids = self.bodies_or_all(a.bodies.as_ref())?;
        let mut all = BBox3::EMPTY;
        let mut per = Vec::new();
        for id in &ids {
            let bb = self.state().body(*id).expect("resolved").solid.bbox();
            all = all.union(&bb);
            per.push(json!({"body": id.0, "min": self.pt(bb.min), "max": self.pt(bb.max), "size": self.pt(bb.size())}));
        }
        Ok(json!({"min": self.pt(all.min), "max": self.pt(all.max), "size": self.pt(all.size()), "center": self.pt(all.center()), "bodies": per}))
    }
}
