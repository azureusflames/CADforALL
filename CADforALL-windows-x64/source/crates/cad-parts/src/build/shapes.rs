//! Geometry helpers shared by the part generators: revolved (r, z)
//! profiles, hexagon prisms, sockets, chamfer cones, retagging, threads.
//!
//! Every part is built in its local frame with the axis on Z. Face tags are
//! `Role::Side` with an index from the ranges below (persistent across size
//! changes because the same generator always uses the same codes).

use crate::error::PResult;
use cad_core::{Axis, DVec2, DVec3, FaceTag, Plane, Role};
use cad_geom::{Curve2, Loop2, Region2, Segment2};
use cad_kernel::{BoolOp, Solid};
use cad_mech::build::{build_thread_tool, ThreadTool};
use cad_mech::thread::{ThreadForm, ThreadGeometry};
use std::f64::consts::{PI, TAU};

/// Tag index ranges of the pieces a part is combined from.
pub mod tags {
    /// Revolved main body: index = profile segment source.
    pub const BODY: u64 = 0;
    /// Hexagon prism (hex heads, nuts).
    pub const HEX: u64 = 200;
    /// Hex socket.
    pub const SOCKET: u64 = 300;
    /// Chamfer / collar cones.
    pub const CHAMFER: u64 = 400;
    /// Thread tool faces.
    pub const THREAD: u64 = 10_000;
    /// Balls of a bearing (index + ball number).
    pub const BALL: u64 = 1_000;
    /// Extra pieces of the hardware-expansion parts (flanges, wings,
    /// T-nut plan cuts, ring holes, radial holes).
    pub const EXTRA: u64 = 700;
    /// Plain (tap-drill) holes.
    pub const HOLE: u64 = 600;
}

/// 2D path in the (r, z) half plane, closed automatically.
pub struct Profile {
    segs: Vec<Segment2>,
    cur: DVec2,
    next_source: u64,
}

impl Profile {
    pub fn start(r: f64, z: f64) -> Profile {
        Profile { segs: Vec::new(), cur: DVec2::new(r, z), next_source: 1 }
    }
    pub fn line(mut self, r: f64, z: f64) -> Profile {
        let b = DVec2::new(r, z);
        if (b - self.cur).length() > 1e-9 {
            self.segs.push(Segment2 { curve: Curve2::Line { a: self.cur, b }, source: self.next_source });
        }
        self.next_source += 1;
        self.cur = b;
        self
    }
    /// Arc to (r, z) around `center` (ccw in the (r, z) plane if `ccw`).
    pub fn arc(mut self, r: f64, z: f64, center: (f64, f64), ccw: bool) -> Profile {
        let c = DVec2::new(center.0, center.1);
        let b = DVec2::new(r, z);
        let radius = (self.cur - c).length();
        let a0 = (self.cur - c).y.atan2((self.cur - c).x);
        let a1 = (b - c).y.atan2((b - c).x);
        self.segs.push(Segment2 { curve: Curve2::Arc { center: c, radius, start_angle: a0, end_angle: a1, ccw }, source: self.next_source });
        self.next_source += 1;
        self.cur = b;
        self
    }
    /// Close back to the first point and return the region (CCW).
    pub fn region(self) -> Region2 {
        let start = self.segs.first().map(|s| s.curve.start()).unwrap_or(self.cur);
        let p = self.line(start.x, start.y);
        let mut outer = Loop2 { segments: p.segs };
        if outer.signed_area(1e-3) < 0.0 {
            outer.reverse();
        }
        Region2 { outer, holes: vec![] }
    }
}

/// Revolve a profile in the XZ plane (x = radius) a full turn about Z.
pub fn revolve(feature: u64, p: Profile) -> PResult<Solid> {
    let region = p.region();
    Ok(cad_kernel::revolve(feature, &Plane::XZ, &[region], &Axis::Z, 0.0, TAU)?)
}

/// Rewrite every face tag into `Role::Side` with `base + local index`.
pub fn retag(s: &Solid, feature: u64, base: u64) -> Solid {
    s.retagged(|t| {
        let local = match t.role {
            Role::StartCap => 98,
            Role::EndCap => 99,
            Role::Side => t.index,
            _ => 97,
        };
        FaceTag::new(feature, Role::Side, base + local, t.sub)
    })
}

/// Regular hexagon region with across-flats `s` (corners on ±X).
pub fn hexagon(s: f64) -> Region2 {
    let rc = s / 3f64.sqrt(); // circumradius
    let pts: Vec<DVec2> = (0..6).map(|i| DVec2::from_angle(i as f64 * PI / 3.0) * rc).collect();
    let segments = (0..6)
        .map(|i| Segment2 { curve: Curve2::Line { a: pts[i], b: pts[(i + 1) % 6] }, source: i as u64 + 1 })
        .collect();
    Region2 { outer: Loop2 { segments }, holes: vec![] }
}

/// Hexagon prism from z0 to z1, tagged in `base`.
pub fn hex_prism(feature: u64, s: f64, z0: f64, z1: f64, base: u64) -> PResult<Solid> {
    let x = cad_kernel::extrude(feature, &Plane::XY, &[hexagon(s)], DVec3::Z, z0, z1, 0.0)?;
    Ok(retag(&x, feature, base))
}

/// Cut a hex socket (key size `s`, depth `t`) into the face at `z_top`
/// going toward −Z (`down` = true) or +Z.
pub fn cut_socket(feature: u64, body: &Solid, s: f64, t: f64, z_top: f64, down: bool) -> PResult<Solid> {
    let over = 0.5 + s * 0.1;
    let tool = if down { hex_prism(feature, s, z_top - t, z_top + over, tags::SOCKET)? } else { hex_prism(feature, s, z_top - over, z_top + t, tags::SOCKET)? };
    Ok(cad_kernel::boolean(body, &tool, BoolOp::Difference)?)
}

/// Body of revolution used to chamfer hexagon corners: radius `rc` with
/// 30° chamfers starting at Ø `dw` on the requested ends, z0..z1.
pub fn chamfer_body(feature: u64, rc: f64, dw: f64, z0: f64, z1: f64, bottom: bool, top: bool) -> PResult<Solid> {
    let r0 = dw / 2.0;
    let dz = (rc - r0) * 30f64.to_radians().tan();
    let mut p = Profile::start(0.0, z0);
    if bottom {
        p = p.line(r0, z0).line(rc, z0 + dz);
    } else {
        p = p.line(rc, z0);
    }
    if top {
        p = p.line(rc, z1 - dz).line(r0, z1);
    } else {
        p = p.line(rc, z1);
    }
    p = p.line(0.0, z1);
    Ok(retag(&revolve(feature, p)?, feature, tags::CHAMFER))
}

/// Hexagon prism with 30° corner chamfers (bolt heads, nuts).
pub fn chamfered_hex(feature: u64, s: f64, z0: f64, z1: f64, bottom: bool, top: bool) -> PResult<Solid> {
    let hex = hex_prism(feature, s, z0, z1, tags::HEX)?;
    let rc = s / 3f64.sqrt() + 0.01 * s;
    let ch = chamfer_body(feature, rc, 0.95 * s, z0, z1, bottom, top)?;
    Ok(cad_kernel::boolean(&hex, &ch, BoolOp::Intersection)?)
}

/// Cut a modeled external thread (ISO 60°) into a shank of major Ø `d`
/// along +Z from `z0` over `length`; the start (z0) is the free tip.
pub fn external_thread(feature: u64, body: &Solid, d: f64, pitch: f64, z0: f64, length: f64, runout_end: bool) -> PResult<Solid> {
    external_thread_form(feature, body, ThreadForm::Iso60, d, pitch, z0, length, runout_end)
}

/// [`external_thread`] with any thread form (e.g. the 30° flank of
/// screws for plastics).
#[allow(clippy::too_many_arguments)]
pub fn external_thread_form(feature: u64, body: &Solid, form: ThreadForm, d: f64, pitch: f64, z0: f64, length: f64, runout_end: bool) -> PResult<Solid> {
    let geometry = ThreadGeometry::new(form, pitch, false)?;
    let runout = if runout_end { 1.5 * pitch } else { 0.0 };
    let tool = ThreadTool {
        internal: false,
        radius: d / 2.0,
        geometry,
        starts: 1,
        hand: 1.0,
        length,
        extend: [pitch, 0.0],
        chamfer: [true, false],
        runout: [0.0, runout],
    };
    let t = build_thread_tool(feature, &tool)?;
    let t = retag(&cad_mech::build::place(&t, &cad_core::DMat4::from_translation(DVec3::new(0.0, 0.0, z0))), feature, tags::THREAD);
    Ok(cad_kernel::boolean(body, &t, BoolOp::Difference)?)
}

/// Cut a modeled internal thread into a through hole of Ø D1 (tap drill)
/// from z0 to z1 (both ends free).
pub fn internal_thread(feature: u64, body: &Solid, d: f64, pitch: f64, z0: f64, z1: f64) -> PResult<Solid> {
    internal_thread_ends(feature, body, d, pitch, z0, z1, [true, true])
}

/// Cut a modeled internal thread from `z0` to `z1`, specifying whether each
/// end (`[z0, z1]`) exits into free air (`true`) or ends blindly inside
/// material (`false`, smoothly fading out via run-out).
pub fn internal_thread_ends(feature: u64, body: &Solid, d: f64, pitch: f64, z0: f64, z1: f64, free: [bool; 2]) -> PResult<Solid> {
    let geometry = ThreadGeometry::new(ThreadForm::Iso60, pitch, true)?;
    let length = z1 - z0;
    let ro = (1.5 * pitch).min(0.6 * length.max(0.0));
    let tool = ThreadTool {
        internal: true,
        radius: tap_drill(d, pitch) / 2.0,
        geometry,
        starts: 1,
        hand: 1.0,
        length,
        extend: [if free[0] { pitch } else { 0.0 }, if free[1] { pitch } else { 0.0 }],
        chamfer: free,
        runout: [if free[0] { 0.0 } else { ro }, if free[1] { 0.0 } else { ro }],
    };
    let t = build_thread_tool(feature, &tool)?;
    let t = retag(&cad_mech::build::place(&t, &cad_core::DMat4::from_translation(DVec3::new(0.0, 0.0, z0))), feature, tags::THREAD);
    Ok(cad_kernel::boolean(body, &t, BoolOp::Difference)?)
}

/// Basic minor Ø of the internal 60° thread (D1 = D − 1.0825 P).
pub fn tap_drill(d: f64, pitch: f64) -> f64 {
    d - 1.082532 * pitch
}

/// Root Ø of the external ISO thread (d3 = d − 1.2269 P).
pub fn root_diameter(d: f64, pitch: f64) -> f64 {
    d - 1.226869 * pitch
}

/// Closed polygon region (CCW fixed automatically) in plane coordinates.
pub fn polygon(pts: &[(f64, f64)]) -> Region2 {
    let mut p = Profile::start(pts[0].0, pts[0].1);
    for q in &pts[1..] {
        p = p.line(q.0, q.1);
    }
    p.region()
}

/// Full circle region.
pub fn circle(cx: f64, cy: f64, r: f64) -> Region2 {
    let seg = Segment2 { curve: Curve2::Circle { center: DVec2::new(cx, cy), radius: r }, source: 1 };
    Region2 { outer: Loop2 { segments: vec![seg] }, holes: vec![] }
}

/// Extrude regions of `plane` between distances `a` < `b` along its
/// normal, tagged in `base`.
pub fn extrude_on(feature: u64, plane: &Plane, regions: &[Region2], a: f64, b: f64, base: u64) -> PResult<Solid> {
    let x = cad_kernel::extrude(feature, plane, regions, plane.normal, a, b, 0.0)?;
    Ok(retag(&x, feature, base))
}

/// Subtract a plain axial hole of radius `r` from z0 to z1 (ends beyond
/// the faces for a through hole); `point` adds a 118° drill point at z1
/// (only when z1 > z0).
pub fn axial_hole(feature: u64, body: &Solid, r: f64, z0: f64, z1: f64, point: bool) -> PResult<Solid> {
    let tip = if point { r / (59f64.to_radians().tan()) } else { 0.0 };
    let p = Profile::start(0.0, z0).line(r, z0).line(r, z1).line(0.0, z1 + tip);
    let tool = retag(&revolve(feature, p)?, feature, tags::HOLE);
    Ok(cad_kernel::boolean(body, &tool, BoolOp::Difference)?)
}
