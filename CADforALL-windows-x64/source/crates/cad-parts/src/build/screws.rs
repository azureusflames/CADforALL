//! Screws and bolts: socket head (ISO 4762 / ASME B18.3), hex head
//! (ISO 4014 / 4017), button head (ISO 7380), countersunk (ISO 10642), set
//! screws (ISO 4026), inch button / flat heads (ASME B18.3).

use super::shapes::{self, chamfered_hex, cut_socket, external_thread, root_diameter, Profile};
use super::{unknown_size, ThreadMark};
use crate::catalog::{PartKind, PartSpec};
use crate::error::{invalid, PResult};
use crate::tables::imperial::{UncHeadRow, IN, UNC_BUTTON, UNC_FLAT, UNC_SHCS};
use crate::tables::screws::{find, hex_bolt_b, threaded_length, ScrewRow};
use crate::tables::screw_table;
use cad_core::DVec3;
use cad_kernel::{BoolOp, Solid};

/// Resolve the table row (inch rows converted to mm).
pub fn row(spec: &PartSpec) -> PResult<ScrewRow> {
    if spec.kind == PartKind::UncSocketHeadCapScrew {
        let Some(u) = UNC_SHCS.iter().find(|r| r.size.eq_ignore_ascii_case(spec.size.trim())) else { return unknown_size(spec) };
        return Ok(ScrewRow {
            size: u.size,
            d: u.d * IN,
            pitch: IN / u.tpi,
            head: u.head * IN,
            k: u.d * IN,
            key: u.key * IN,
            t: u.t * IN,
            b: (2.0 * u.d + 0.5) * IN,
            l: (u.l.0 * IN, u.l.1 * IN),
        });
    }
    let inch_head = |t: &[UncHeadRow], full: bool| {
        t.iter().find(|r| r.size.eq_ignore_ascii_case(spec.size.trim())).map(|u| ScrewRow {
            size: u.size,
            d: u.d * IN,
            pitch: IN / u.tpi,
            head: u.head * IN,
            k: u.k * IN,
            key: u.key * IN,
            t: u.t * IN,
            b: if full { 0.0 } else { (2.0 * u.d + 0.5) * IN },
            l: (u.l.0 * IN, u.l.1 * IN),
        })
    };
    match spec.kind {
        PartKind::UncButtonHeadScrew => return inch_head(&UNC_BUTTON, true).map_or_else(|| unknown_size(spec), Ok),
        PartKind::UncFlatHeadScrew => return inch_head(&UNC_FLAT, false).map_or_else(|| unknown_size(spec), Ok),
        _ => {}
    }
    let table = screw_table(spec.kind).expect("screw kind");
    find(table, &spec.size).map_or_else(|| unknown_size(spec), Ok)
}

/// Thread length of the screw (ISO rules; see `tables::screws`).
pub fn thread_length(spec: &PartSpec, r: &ScrewRow) -> f64 {
    let l = spec.length;
    let shank = match spec.kind {
        PartKind::CountersunkScrew | PartKind::UncFlatHeadScrew => l - r.k,
        _ => l,
    };
    let b = match spec.kind {
        PartKind::HexBolt => hex_bolt_b(r.d, l),
        PartKind::HexScrew | PartKind::ButtonHeadScrew | PartKind::SetScrew | PartKind::UncButtonHeadScrew => 0.0,
        _ => r.b,
    };
    threaded_length(b, r.d, shank).min(shank)
}

pub fn build(feature: u64, spec: &PartSpec, modeled: bool) -> PResult<(Solid, Vec<ThreadMark>)> {
    let r = row(spec)?;
    let l = spec.length;
    let d = r.d;
    let rr = root_diameter(d, r.pitch) / 2.0;
    let tip_c = (d / 2.0 - rr).max(0.05);
    // Every screw's tip is at z = −l (the length is measured from the head
    // bearing face, or from the top for countersunk and set screws).
    let z_tip = -l;
    let csk = matches!(spec.kind, PartKind::CountersunkScrew | PartKind::UncFlatHeadScrew);
    if csk && l <= r.k + tip_c {
        return invalid(format!("length must exceed the head height {:.2} mm", r.k));
    }
    if l <= 2.0 * tip_c {
        return invalid("screw too short");
    }
    let mut solid = match spec.kind {
        PartKind::SocketHeadCapScrew | PartKind::UncSocketHeadCapScrew => socket_head(feature, &r, l, tip_c)?,
        PartKind::HexBolt | PartKind::HexScrew => hex_head(feature, &r, l, tip_c)?,
        PartKind::ButtonHeadScrew | PartKind::UncButtonHeadScrew => button_head(feature, &r, l, tip_c)?,
        PartKind::CountersunkScrew | PartKind::UncFlatHeadScrew => countersunk(feature, &r, l, tip_c)?,
        _ => set_screw(feature, &r, l, rr)?,
    };
    let lt = thread_length(spec, &r);
    if modeled {
        // Stop a little short of the head so the tool never touches it.
        let lt_eff = lt.min(l - if csk { r.k } else { 0.0 } - 0.3 * r.pitch);
        let full_to_top = spec.kind == PartKind::SetScrew;
        let lt_eff = if full_to_top { l + 0.5 * r.pitch } else { lt_eff };
        solid = external_thread(feature, &solid, d, r.pitch, z_tip, lt_eff, !full_to_top)?;
    }
    let mark = ThreadMark {
        origin: DVec3::new(0.0, 0.0, z_tip),
        dir: DVec3::Z,
        radius: d / 2.0,
        root_radius: rr,
        length: lt,
        pitch: r.pitch,
        internal: false,
        label: thread_label(spec, &r),
    };
    Ok((solid, vec![mark]))
}

pub fn thread_label(spec: &PartSpec, r: &ScrewRow) -> String {
    if spec.kind.is_imperial() { r.size.to_string() } else { format!("{}x{}", r.size, r.pitch) }
}

/// Shank profile from the tip (z = −l) up to `z1`, continuing into the head
/// outline given by `head` (points after the shank top, ending on the axis).
pub(crate) fn shank(l: f64, d: f64, tip_c: f64, z1: f64) -> Profile {
    Profile::start(0.0, -l).line(d / 2.0 - tip_c, -l).line(d / 2.0, -l + tip_c).line(d / 2.0, z1)
}

fn socket_head(feature: u64, r: &ScrewRow, l: f64, tip_c: f64) -> PResult<Solid> {
    let (rk, k) = (r.head / 2.0, r.k);
    let ch = 0.08 * k;
    let p = shank(l, r.d, tip_c, 0.0).line(rk - 0.04 * k, 0.0).line(rk, 0.04 * k).line(rk, k - ch).line(rk - ch, k).line(0.0, k);
    let body = shapes::revolve(feature, p)?;
    cut_socket(feature, &body, r.key, r.t, k, true)
}

fn hex_head(feature: u64, r: &ScrewRow, l: f64, tip_c: f64) -> PResult<Solid> {
    let head = chamfered_hex(feature, r.head, 0.0, r.k, false, true)?;
    // The shank reaches into the head so the union never sees coplanar caps.
    let p = shank(l, r.d, tip_c, 0.5 * r.k).line(0.0, 0.5 * r.k);
    let sh = shapes::revolve(feature, p)?;
    Ok(cad_kernel::boolean(&head, &sh, BoolOp::Union)?)
}

fn button_head(feature: u64, r: &ScrewRow, l: f64, tip_c: f64) -> PResult<Solid> {
    let (rk, k) = (r.head / 2.0, r.k);
    let rim = 0.1 * k;
    let h = k - rim;
    let big_r = (rk * rk + h * h) / (2.0 * h);
    let p = shank(l, r.d, tip_c, 0.0).line(rk, 0.0).line(rk, rim).arc(0.0, k, (0.0, k - big_r), true);
    let body = shapes::revolve(feature, p)?;
    cut_socket(feature, &body, r.key, r.t, k, true)
}

fn countersunk(feature: u64, r: &ScrewRow, l: f64, tip_c: f64) -> PResult<Solid> {
    let rk = r.head / 2.0;
    // 90° head: cone from Ø d at z = −k to Ø d_k at the top (z = 0); a
    // small cylindrical rim keeps the top edge from being knife sharp.
    let rim = 0.02 * r.k;
    let p = shank(l, r.d, tip_c, -r.k).line(rk - rim, -rim).line(rk - rim, 0.0).line(0.0, 0.0);
    let body = shapes::revolve(feature, p)?;
    cut_socket(feature, &body, r.key, r.t, 0.0, true)
}

fn set_screw(feature: u64, r: &ScrewRow, l: f64, rr: f64) -> PResult<Solid> {
    let rp = r.head / 2.0;
    let rd = r.d / 2.0;
    let pc = (rd - rp).min(0.45 * l);
    let tc = (rd - rr).min(0.2 * l);
    let p = Profile::start(0.0, -l).line(rp.min(rd), -l).line(rd, -l + pc).line(rd, -tc).line(rd - tc, 0.0).line(0.0, 0.0);
    let body = shapes::revolve(feature, p)?;
    let t = r.t.min(0.6 * l);
    cut_socket(feature, &body, r.key, t, 0.0, true)
}
