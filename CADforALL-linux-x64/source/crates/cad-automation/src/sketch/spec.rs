//! LLM-friendly sketch entity and constraint specs, and building entities.

use crate::protocol::args::{EntRef, OneOrMany, Qty, P2};
use crate::protocol::{CmdError, CmdResult};
use cad_core::DVec2;
use cad_sketch::{Geometry, Sketch};
use serde::Deserialize;

/// One entity to draw. Exactly one shape field must be set.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntitySpec {
    pub point: Option<P2>,
    pub line: Option<[P2; 2]>,
    pub polyline: Option<PolylineSpec>,
    pub rect: Option<RectSpec>,
    pub circle: Option<CircleSpec>,
    pub arc: Option<ArcSpec>,
    pub polygon: Option<PolygonSpec>,
    pub slot: Option<SlotSpec>,
    /// Text (ADR-031), see [`super::text_spec::TextSpec`].
    pub text: Option<super::text_spec::TextSpec>,
    /// Construction geometry is ignored by region detection.
    #[serde(default)]
    pub construction: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolylineSpec {
    pub points: Vec<P2>,
    #[serde(default)]
    pub closed: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RectSpec {
    pub corner: Option<P2>,
    pub center: Option<P2>,
    pub size: P2,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CircleSpec {
    pub center: P2,
    pub radius: Option<f64>,
    pub diameter: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArcSpec {
    pub center: Option<P2>,
    pub radius: Option<f64>,
    /// Degrees, counter-clockwise from +x of the sketch.
    pub start_angle: Option<f64>,
    pub end_angle: Option<f64>,
    pub start: Option<P2>,
    pub mid: Option<P2>,
    pub end: Option<P2>,
    #[serde(default)]
    pub clockwise: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolygonSpec {
    pub center: P2,
    pub sides: usize,
    /// Circumradius (inscribed, default) or inradius (`inscribed: false`).
    pub radius: f64,
    #[serde(default = "yes")]
    pub inscribed: bool,
    /// Rotation of the first vertex (or first edge midpoint) in degrees.
    #[serde(default)]
    pub angle: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotSpec {
    pub start: P2,
    pub end: P2,
    pub width: f64,
}

fn yes() -> bool {
    true
}

/// One constraint or dimension. Exactly one kind field must be set; dimensions need `value`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConstraintSpec {
    pub coincident: Option<Vec<EntRef>>,
    pub horizontal: Option<OneOrMany<EntRef>>,
    pub vertical: Option<OneOrMany<EntRef>>,
    pub parallel: Option<Vec<EntRef>>,
    pub perpendicular: Option<Vec<EntRef>>,
    pub tangent: Option<Vec<EntRef>>,
    pub equal: Option<Vec<EntRef>>,
    pub concentric: Option<Vec<EntRef>>,
    pub collinear: Option<Vec<EntRef>>,
    pub midpoint: Option<Vec<EntRef>>,
    pub point_on: Option<Vec<EntRef>>,
    pub symmetric: Option<Vec<EntRef>>,
    pub fix: Option<EntRef>,
    pub distance: Option<Vec<EntRef>>,
    pub hdistance: Option<OneOrMany<EntRef>>,
    pub vdistance: Option<OneOrMany<EntRef>>,
    pub length: Option<EntRef>,
    pub radius: Option<EntRef>,
    pub diameter: Option<EntRef>,
    pub angle: Option<Vec<EntRef>>,
    pub value: Option<Qty>,
}

/// What one entity spec created: main entity, named parts, curves in order.
#[derive(Clone, Debug, Default)]
pub struct Created {
    pub kind: &'static str,
    pub main: u64,
    pub parts: Vec<(String, u64)>,
    pub curves: Vec<u64>,
}

impl Created {
    pub fn part(&self, name: &str) -> Option<u64> {
        let n = name.trim().to_ascii_lowercase();
        if let Some(p) = self.parts.iter().find(|(k, _)| *k == n) {
            return Some(p.1);
        }
        n.parse::<usize>().ok().and_then(|i| self.curves.get(i).copied())
    }
}

fn arc_parts(sk: &Sketch, id: u64) -> Vec<(String, u64)> {
    match sk.geometry(id) {
        Some(Geometry::Arc { center, start, end, .. }) => vec![("center".into(), *center), ("start".into(), *start), ("end".into(), *end)],
        _ => vec![],
    }
}

fn line_pts(sk: &Sketch, id: u64) -> (u64, u64) {
    sk.geometry(id).and_then(|g| g.endpoints()).unwrap_or((0, 0))
}

impl EntitySpec {
    fn shape_count(&self) -> usize {
        [self.point.is_some(), self.line.is_some(), self.polyline.is_some(), self.rect.is_some(), self.circle.is_some(), self.arc.is_some(), self.polygon.is_some(), self.slot.is_some(), self.text.is_some()]
            .iter()
            .filter(|b| **b)
            .count()
    }

    /// Draw this entity into `sk`; `k` converts document length units to mm.
    pub fn build(&self, sk: &mut Sketch, k: f64) -> CmdResult<Created> {
        if self.shape_count() != 1 {
            return Err(CmdError::bad("each entity needs exactly one of: point, line, polyline, rect, circle, arc, polygon, slot, text")
                .with_hint("example: {\"rect\": {\"corner\": [0, 0], \"size\": [40, 20]}}"));
        }
        let p = |v: P2| DVec2::new(v[0] * k, v[1] * k);
        let first = sk.next_id;
        let mut c = self.build_shape(sk, &p, k)?;
        if self.construction {
            let ids: Vec<u64> = sk.entities.keys().copied().filter(|i| *i >= first).collect();
            for id in ids {
                if !sk.geometry(id).is_some_and(|g| g.is_point()) {
                    sk.set_construction(id, true);
                }
            }
        }
        c.parts.iter_mut().for_each(|(n, _)| *n = n.to_ascii_lowercase());
        Ok(c)
    }

    fn build_shape(&self, sk: &mut Sketch, p: &dyn Fn(P2) -> DVec2, k: f64) -> CmdResult<Created> {
        if let Some(pt) = self.point {
            let id = sk.add_point(p(pt));
            return Ok(Created { kind: "point", main: id, parts: vec![("point".into(), id)], curves: vec![] });
        }
        if let Some([a, b]) = self.line {
            if (p(a) - p(b)).length() < 1e-9 {
                return Err(CmdError::invalid("line end points coincide"));
            }
            let id = sk.add_line(p(a), p(b));
            let (s, e) = line_pts(sk, id);
            return Ok(Created { kind: "line", main: id, parts: vec![("start".into(), s), ("end".into(), e)], curves: vec![id] });
        }
        if let Some(pl) = &self.polyline {
            return polyline(sk, pl, p);
        }
        if let Some(r) = &self.rect {
            return rect(sk, r, p);
        }
        if let Some(ci) = &self.circle {
            let r = match (ci.radius, ci.diameter) {
                (Some(r), _) => r,
                (None, Some(d)) => d / 2.0,
                _ => return Err(CmdError::bad("circle needs \"radius\" or \"diameter\"")),
            } * k;
            if r <= 0.0 {
                return Err(CmdError::invalid("circle radius must be positive"));
            }
            let id = sk.add_circle(p(ci.center), r);
            let center = match sk.geometry(id) {
                Some(Geometry::Circle { center, .. }) => *center,
                _ => 0,
            };
            return Ok(Created { kind: "circle", main: id, parts: vec![("center".into(), center)], curves: vec![id] });
        }
        if let Some(a) = &self.arc {
            return arc(sk, a, p, k);
        }
        if let Some(pg) = &self.polygon {
            let ang = pg.angle.to_radians();
            let center = p(pg.center);
            let point = center + DVec2::new(ang.cos(), ang.sin()) * pg.radius * k;
            let ids = cad_sketch::ops::polygon(sk, center, point, pg.sides, pg.inscribed).map_err(|e| CmdError::invalid(e.to_string()))?;
            let cpt = match sk.geometry(ids.circumcircle) {
                Some(Geometry::Circle { center, .. }) => *center,
                _ => 0,
            };
            let mut parts = vec![("center".to_string(), cpt), ("circle".to_string(), ids.circumcircle)];
            parts.extend(ids.lines.iter().enumerate().map(|(i, l)| (format!("side{i}"), *l)));
            parts.extend(ids.vertices.iter().enumerate().map(|(i, v)| (format!("vertex{i}"), *v)));
            return Ok(Created { kind: "polygon", main: ids.circumcircle, parts, curves: ids.lines.clone() });
        }
        if let Some(s) = &self.slot {
            let ids = cad_sketch::ops::slot(sk, p(s.start), p(s.end), s.width * k).map_err(|e| CmdError::invalid(e.to_string()))?;
            let c0 = arc_parts(sk, ids.arcs[0]).first().map(|x| x.1).unwrap_or(0);
            let c1 = arc_parts(sk, ids.arcs[1]).first().map(|x| x.1).unwrap_or(0);
            let parts = vec![
                ("arc0".into(), ids.arcs[0]),
                ("arc1".into(), ids.arcs[1]),
                ("side0".into(), ids.lines[0]),
                ("side1".into(), ids.lines[1]),
                ("centerline".into(), ids.center_line),
                ("center0".into(), c0),
                ("center1".into(), c1),
            ];
            return Ok(Created { kind: "slot", main: ids.center_line, parts, curves: vec![ids.arcs[0], ids.lines[0], ids.arcs[1], ids.lines[1]] });
        }
        if let Some(t) = &self.text {
            return t.build(sk, p, k);
        }
        Err(CmdError::bad("empty entity"))
    }
}

fn polyline(sk: &mut Sketch, pl: &PolylineSpec, p: &dyn Fn(P2) -> DVec2) -> CmdResult<Created> {
    if pl.points.len() < 2 || (pl.closed && pl.points.len() < 3) {
        return Err(CmdError::invalid("a polyline needs at least 2 points (3 when closed)"));
    }
    let pts: Vec<u64> = pl.points.iter().map(|v| sk.add_point(p(*v))).collect();
    let n = pts.len();
    let segs = if pl.closed { n } else { n - 1 };
    let mut curves = Vec::new();
    for i in 0..segs {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        if (sk.point_pos(a).unwrap_or_default() - sk.point_pos(b).unwrap_or_default()).length() < 1e-9 {
            return Err(CmdError::invalid(format!("polyline points {i} and {} coincide", (i + 1) % n)));
        }
        curves.push(sk.add_line_between(a, b));
    }
    let mut parts: Vec<(String, u64)> = curves.iter().enumerate().map(|(i, c)| (format!("seg{i}"), *c)).collect();
    parts.extend(pts.iter().enumerate().map(|(i, v)| (format!("pt{i}"), *v)));
    Ok(Created { kind: "polyline", main: curves[0], parts, curves })
}

fn rect(sk: &mut Sketch, r: &RectSpec, p: &dyn Fn(P2) -> DVec2) -> CmdResult<Created> {
    let size = p(r.size).abs();
    if size.x < 1e-9 || size.y < 1e-9 {
        return Err(CmdError::invalid("rectangle size must be non-zero"));
    }
    let (lines, center) = match (r.corner, r.center) {
        (Some(c), None) => {
            let a = p(c);
            let b = a + p(r.size);
            (cad_sketch::ops::rectangle(sk, a.min(b), a.max(b)), None)
        }
        (None, Some(c)) => {
            let (l, cp) = cad_sketch::ops::center_rectangle(sk, p(c), p(c) + size * 0.5);
            (l, Some(cp))
        }
        _ => return Err(CmdError::bad("rect needs either \"corner\" (lower-left) or \"center\", plus \"size\": [w, h]")),
    };
    let names = ["bottom", "right", "top", "left"];
    let mut parts: Vec<(String, u64)> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        parts.push((names[i].into(), *l));
        parts.push((format!("side{i}"), *l));
        parts.push((format!("corner{i}"), line_pts(sk, *l).0));
    }
    if let Some(c) = center {
        parts.push(("center".into(), c));
    }
    Ok(Created { kind: "rect", main: lines[0], parts, curves: lines.to_vec() })
}

fn arc(sk: &mut Sketch, a: &ArcSpec, p: &dyn Fn(P2) -> DVec2, k: f64) -> CmdResult<Created> {
    let ccw = !a.clockwise;
    let id = match (a.center, a.start, a.mid, a.end) {
        (_, Some(s), Some(m), Some(e)) => cad_sketch::ops::arc_3pt(sk, p(s), p(m), p(e)).map_err(|e| CmdError::invalid(e.to_string()))?,
        (Some(c), Some(s), None, Some(e)) => cad_sketch::ops::center_point_arc(sk, p(c), p(s), p(e), ccw).map_err(|e| CmdError::invalid(e.to_string()))?,
        (Some(c), None, None, None) => {
            let (Some(r), Some(a0), Some(a1)) = (a.radius, a.start_angle, a.end_angle) else {
                return Err(arc_usage());
            };
            if r <= 0.0 {
                return Err(CmdError::invalid("arc radius must be positive"));
            }
            let c = p(c);
            let at = |deg: f64| c + DVec2::new(deg.to_radians().cos(), deg.to_radians().sin()) * r * k;
            sk.add_arc(c, at(a0), at(a1), ccw)
        }
        _ => return Err(arc_usage()),
    };
    Ok(Created { kind: "arc", main: id, parts: arc_parts(sk, id), curves: vec![id] })
}

fn arc_usage() -> CmdError {
    CmdError::bad("arc needs {center, radius, start_angle, end_angle} (degrees, CCW), or {start, mid, end}, or {center, start, end}")
}
