//! Hole tool solid: the half profile (radius, depth) revolved about the
//! hole axis. Local frame: entry point at the origin, axis +Z pointing into
//! the material. Every face is tagged `Role::Side` with
//! `index = (hole + 1) << 8 | part` (see [`part`]), so references to a
//! hole's wall / counterbore floor survive regeneration.

use super::heads::{Counterbore, Countersink};
use super::spec::{Counterdrill, HoleDims, HoleType};
use crate::error::{invalid, MResult};
use cad_core::{Axis, DVec2, Plane};
use cad_geom::{Curve2, Loop2, Region2, Segment2};
use cad_kernel::Solid;

/// Face kinds of a hole (low byte of the face tag index).
pub mod part {
    /// Segment on the axis (produces no face).
    pub const AXIS: u64 = 0;
    pub const WALL: u64 = 1;
    /// Conical drill point.
    pub const TIP: u64 = 2;
    /// Flat bottom of a blind hole / exit cap of a through hole.
    pub const BOTTOM: u64 = 3;
    pub const CBORE_FLOOR: u64 = 4;
    pub const CBORE_WALL: u64 = 5;
    pub const CSINK: u64 = 6;
    pub const CDRILL_WALL: u64 = 7;
    pub const CDRILL_CONE: u64 = 8;
    /// Entry cap (above the surface, normally removed by the cut).
    pub const TOP: u64 = 9;
    /// Bit set on faces of a modeled thread (low 7 bits = thread face).
    pub const THREAD: u64 = 0x80;
}

/// Face tag index of `part` of hole number `hole` (0-based).
pub fn face_index(hole: usize, part: u64) -> u64 {
    ((hole as u64 + 1) << 8) | part
}

/// Inverse of [`face_index`]: (hole, part).
pub fn decode_face_index(index: u64) -> Option<(usize, u64)> {
    let h = index >> 8;
    (1..(1 << 24)).contains(&h).then(|| ((h - 1) as usize, index & 0xff))
}

/// End of the drilled cylinder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HoleBottom {
    Flat,
    /// Drill point with this included angle (radians, e.g. 118°).
    Point(f64),
}

/// Geometry of one hole tool (mm, radians).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoleTool {
    pub diameter: f64,
    /// Length of the full-diameter part, measured from the entry plane.
    pub depth: f64,
    pub bottom: HoleBottom,
    pub cbore: Option<Counterbore>,
    pub csink: Option<Countersink>,
    pub cdrill: Option<Counterdrill>,
    /// How far the tool starts above the entry plane (keeps the cut from
    /// being exactly flush with the entry face).
    pub extend: f64,
}

impl HoleTool {
    pub fn new(d: &HoleDims, depth: f64, bottom: HoleBottom) -> HoleTool {
        let pick = |t: HoleType| d.hole_type == t;
        HoleTool {
            diameter: d.diameter,
            depth,
            bottom,
            cbore: d.cbore.filter(|_| pick(HoleType::Counterbore)),
            csink: d.csink.filter(|_| pick(HoleType::Countersink)),
            cdrill: d.cdrill.filter(|_| pick(HoleType::Counterdrill)),
            extend: 0.02 * d.entry_diameter() + 0.01,
        }
    }

    /// Depth (from the entry plane) where the full hole diameter starts.
    pub fn shoulder_depth(&self) -> f64 {
        let r = self.diameter / 2.0;
        if let Some(c) = self.cbore {
            c.depth
        } else if let Some(c) = self.csink {
            (c.diameter / 2.0 - r) / (c.angle / 2.0).tan()
        } else if let Some(c) = self.cdrill {
            c.depth + (c.diameter / 2.0 - r) / (c.angle / 2.0).tan()
        } else {
            0.0
        }
    }

    /// Total length of the tool below the entry plane (incl. drill point).
    pub fn total_depth(&self) -> f64 {
        match self.bottom {
            HoleBottom::Flat => self.depth,
            HoleBottom::Point(a) => self.depth + self.diameter / 2.0 / (a / 2.0).tan(),
        }
    }
}

/// The closed half profile in (radius, depth) coordinates, CCW.
pub fn hole_profile(t: &HoleTool, hole: usize) -> MResult<Region2> {
    let r = t.diameter / 2.0;
    if !r.is_finite() || r <= 0.0 || !t.depth.is_finite() || t.depth <= 0.0 {
        return invalid("hole diameter and depth must be positive");
    }
    let shoulder = t.shoulder_depth();
    if shoulder >= t.depth - 1e-6 {
        return invalid(format!("hole depth {:.3} must exceed the counterbore / countersink depth {shoulder:.3}", t.depth));
    }
    let e = t.extend.max(0.0);
    let p = |x: f64, z: f64| DVec2::new(x, z);
    let mut pts: Vec<(DVec2, u64)> = Vec::new(); // point, part of the segment starting there
    if let Some(c) = t.cbore {
        let rc = c.diameter / 2.0;
        pts.push((p(0.0, -e), part::TOP));
        pts.push((p(rc, -e), part::CBORE_WALL));
        pts.push((p(rc, c.depth), part::CBORE_FLOOR));
        pts.push((p(r, c.depth), part::WALL));
    } else if let Some(c) = t.csink {
        let tan = (c.angle / 2.0).tan();
        pts.push((p(0.0, -e), part::TOP));
        pts.push((p(c.diameter / 2.0 + e * tan, -e), part::CSINK));
        pts.push((p(r, shoulder), part::WALL));
    } else if let Some(c) = t.cdrill {
        let rd = c.diameter / 2.0;
        pts.push((p(0.0, -e), part::TOP));
        pts.push((p(rd, -e), part::CDRILL_WALL));
        pts.push((p(rd, c.depth), part::CDRILL_CONE));
        pts.push((p(r, shoulder), part::WALL));
    } else {
        pts.push((p(0.0, -e), part::TOP));
        pts.push((p(r, -e), part::WALL));
    }
    match t.bottom {
        HoleBottom::Flat => {
            pts.push((p(r, t.depth), part::BOTTOM));
            pts.push((p(0.0, t.depth), part::AXIS));
        }
        HoleBottom::Point(a) => {
            if !a.is_finite() || a <= 0.0 || a >= std::f64::consts::PI {
                return invalid("drill point angle must be between 0° and 180°");
            }
            pts.push((p(r, t.depth), part::TIP));
            pts.push((p(0.0, t.total_depth()), part::AXIS));
        }
    }
    let n = pts.len();
    let segments = (0..n)
        .map(|i| Segment2 { curve: Curve2::Line { a: pts[i].0, b: pts[(i + 1) % n].0 }, source: face_index(hole, pts[i].1) })
        .collect();
    let mut outer = Loop2 { segments };
    if outer.signed_area(1e-6) < 0.0 {
        outer.reverse();
    }
    Ok(Region2 { outer, holes: vec![] })
}

/// Revolve the profile into the local tool solid (axis +Z from the origin).
pub fn build_hole_tool(feature: u64, hole: usize, t: &HoleTool) -> MResult<Solid> {
    let region = hole_profile(t, hole)?;
    Ok(cad_kernel::revolve(feature, &Plane::XZ, &[region], &Axis::Z, 0.0, std::f64::consts::TAU)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::{FaceTag, Role};
    use cad_geom::Surface;
    use std::f64::consts::PI;

    fn simple(depth: f64, bottom: HoleBottom) -> HoleTool {
        HoleTool { diameter: 6.0, depth, bottom, cbore: None, csink: None, cdrill: None, extend: 0.0 }
    }

    #[test]
    fn flat_hole_is_a_cylinder() {
        let s = build_hole_tool(5, 0, &simple(10.0, HoleBottom::Flat)).unwrap();
        assert!((s.volume() - PI * 9.0 * 10.0).abs() / (PI * 90.0) < 3e-3, "{}", s.volume());
        let wall = s.face(FaceTag::new(5, Role::Side, face_index(0, part::WALL), 0)).unwrap();
        assert!(matches!(wall.surface, Surface::Cylinder { radius, .. } if (radius - 3.0).abs() < 1e-12));
        let bb = s.bbox();
        assert!(bb.min.z.abs() < 1e-9 && (bb.max.z - 10.0).abs() < 1e-9);
    }

    #[test]
    fn drill_point_adds_a_cone() {
        let t = simple(10.0, HoleBottom::Point(118f64.to_radians()));
        let s = build_hole_tool(5, 2, &t).unwrap();
        let tip = 3.0 / (59f64.to_radians()).tan();
        assert!((t.total_depth() - 10.0 - tip).abs() < 1e-12);
        let expect = PI * 9.0 * 10.0 + PI * 9.0 * tip / 3.0;
        assert!((s.volume() - expect).abs() / expect < 3e-3);
        let cone = s.face(FaceTag::new(5, Role::Side, face_index(2, part::TIP), 0)).unwrap();
        assert!(matches!(cone.surface, Surface::Cone { .. }));
    }

    #[test]
    fn counterbore_and_countersink_volumes() {
        let mut t = simple(20.0, HoleBottom::Flat);
        t.diameter = 6.6;
        t.cbore = Some(Counterbore { diameter: 11.0, depth: 6.5 });
        let s = build_hole_tool(1, 0, &t).unwrap();
        let expect = PI * (5.5f64.powi(2) * 6.5 + 3.3f64.powi(2) * 13.5);
        assert!((s.volume() - expect).abs() / expect < 3e-3);
        assert!(s.face(FaceTag::new(1, Role::Side, face_index(0, part::CBORE_FLOOR), 0)).is_some());
        let mut k = simple(20.0, HoleBottom::Flat);
        k.diameter = 6.6;
        k.csink = Some(Countersink { diameter: 12.4, angle: PI / 2.0 });
        let s = build_hole_tool(1, 3, &k).unwrap();
        let hc = 6.2 - 3.3;
        let expect = PI * hc / 3.0 * (6.2f64.powi(2) + 6.2 * 3.3 + 3.3f64.powi(2)) + PI * 3.3f64.powi(2) * (20.0 - hc);
        assert!((s.volume() - expect).abs() / expect < 3e-3, "{} {expect}", s.volume());
        assert!(matches!(s.face(FaceTag::new(1, Role::Side, face_index(3, part::CSINK), 0)).unwrap().surface, Surface::Cone { .. }));
    }

    #[test]
    fn too_shallow_is_rejected() {
        let mut t = simple(5.0, HoleBottom::Flat);
        t.cbore = Some(Counterbore { diameter: 11.0, depth: 6.5 });
        assert!(hole_profile(&t, 0).is_err());
    }

    #[test]
    fn index_round_trip() {
        assert_eq!(decode_face_index(face_index(7, part::CSINK)), Some((7, part::CSINK)));
        assert_eq!(decode_face_index(0x12), None);
    }
}
