//! Gear solids for every [`GearType`].

use super::helix::helix_section;
use super::stack::{stack_solid, Motion, Stack};
use crate::error::{invalid, MResult};
use crate::gear::bevel;
use crate::gear::bore::{bore_extent, bore_loop};
use crate::gear::generate::{generate, RackCutter};
use crate::gear::internal::internal_region;
use crate::gear::outline::{tooth_curves, toothed_loop};
use crate::gear::rack::rack_region;
use crate::gear::source;
use crate::gear::worm::worm_axial_profile;
use crate::gear::{GearDims, GearSpec, GearType};
use cad_core::{DVec2, DVec3, FaceTag, Plane, Role};
use cad_geom::{Curve2, Loop2, Region2, Segment2};
use super::sample::Tol;
use cad_kernel::{BoolOp, Solid};
use std::f64::consts::TAU;

/// Profile fitting tolerance for module `m`.
/// At build resolutions finer than the default the fit is tightened to half
/// the chord tolerance so the fitted flank never dominates the deviation.
fn fit_tol(m: f64) -> f64 {
    let legacy = (0.0015 * m).clamp(1e-4, 0.02);
    let r = cad_kernel::resolution::current();
    if r.is_legacy() {
        return legacy;
    }
    let (chord, _) = r.tol_for(20.0 * m, (2.0 * legacy, 0.1));
    (0.5 * chord).clamp(1e-4, 0.02).min(legacy.max(0.5 * chord))
}

/// Display tolerance: fine enough for smooth flanks, coarse enough to keep
/// z = 40 helical gears well under 100k triangles.
fn tess(d: &GearDims, s: &GearSpec) -> Tol {
    let size = d.outside_diameter.max(d.root_diameter).max(10.0 * s.module);
    let legacy = ((0.004 * s.module).min(size * 5e-4).max(1e-4), 0.12);
    let (chord, angle) = cad_kernel::resolution::current().tol_for(size, legacy);
    Tol { chord, angle }
}

/// Toothed outer loop of an external cylindrical gear (spur, helical,
/// herringbone, worm wheel), with an optional tip radius override.
fn external_loop(s: &GearSpec, d: &GearDims, tip_radius: Option<f64>) -> MResult<Loop2> {
    let m = s.module;
    let c = RackCutter {
        teeth: s.teeth as f64,
        module: d.transverse_module,
        alpha: d.transverse_pressure_angle,
        shift: s.profile_shift * m,
        dedendum: s.dedendum * m,
        fillet: s.root_fillet * m,
        backlash: s.backlash,
        tip_radius: tip_radius.unwrap_or(d.outside_diameter / 2.0),
    };
    let mut h = generate(&c)?;
    if let Some(t) = &s.tip_relief {
        crate::gear::relief::apply_tip_relief(&mut h, t);
    }
    Ok(toothed_loop(&tooth_curves(&h, fit_tol(m), |p| p), s.teeth))
}

/// Toothed loop of a bevel gear's back face (Tredgold projection).
pub(crate) fn bevel_loop(s: &GearSpec) -> MResult<Loop2> {
    let m = s.module;
    let delta = bevel::pitch_cone_angle(s);
    let zv = bevel::virtual_teeth(s);
    let rv = m * zv / 2.0;
    let r = m * s.teeth as f64 / 2.0;
    let c = RackCutter {
        teeth: zv,
        module: m,
        // Spiral bevels: transverse pressure angle at the heel.
        alpha: (s.pressure_angle.tan() / s.spiral_angle.cos()).atan(),
        shift: s.profile_shift * m,
        dedendum: s.dedendum * m,
        fillet: s.root_fillet * m,
        backlash: s.backlash,
        tip_radius: rv + (s.addendum + s.profile_shift) * m,
    };
    let mut h = generate(&c)?;
    if let Some(t) = &s.tip_relief {
        // Start diameter given on the bevel's back face → virtual gear.
        let rs = rv + (t.start_diameter / 2.0 - r) / delta.cos();
        crate::gear::relief::apply_tip_relief(&mut h, &crate::gear::TipRelief { start_diameter: 2.0 * rs, ..*t });
    }
    // Rotate the virtual tooth so its spacing matches z (map keeps tooth centre on +X).
    Ok(toothed_loop(&tooth_curves(&h, fit_tol(m), |p| bevel::tredgold_map(p, rv, r, delta)), s.teeth))
}

/// The 2D section of the gear at z = 0 (local frame), including the bore
/// unless `with_bore` is false.
pub fn gear_region(s: &GearSpec, with_bore: bool) -> MResult<Region2> {
    s.validate()?;
    let d = GearDims::of(s);
    let mut r = match s.kind {
        GearType::Rack => return rack_region(s),
        GearType::Internal => return internal_region(s, &d, fit_tol(s.module)),
        GearType::Worm => Region2 { outer: helix_section(&worm_axial_profile(s), s.starts, s.hand.sign(), fit_tol(s.module)), holes: vec![] },
        GearType::Bevel => Region2 { outer: bevel_loop(s)?, holes: vec![] },
        GearType::WormWheel => Region2 { outer: external_loop(s, &d, Some(d.outside_diameter / 2.0 + 0.25 * s.module))?, holes: vec![] },
        _ => Region2 { outer: external_loop(s, &d, None)?, holes: vec![] },
    };
    if with_bore && let Some(h) = bore_loop(&s.bore)? {
        r.holes.push(h);
    }
    Ok(r)
}

/// Smallest radius of the toothed section (root circle; worm: core).
fn min_section_radius(s: &GearSpec, d: &GearDims) -> f64 {
    match s.kind {
        GearType::Bevel => {
            let k = 1.0 - bevel::axial_height(s) / bevel::apex_height(s);
            (d.pitch_diameter / 2.0 - s.dedendum * s.module * bevel::pitch_cone_angle(s).cos()) * k
        }
        _ => d.root_diameter / 2.0,
    }
}

/// Build the gear solid in its local frame (see the crate docs).
pub fn build_gear(feature: u64, s: &GearSpec) -> MResult<Solid> {
    s.validate()?;
    let d = GearDims::of(s);
    let tp = tess(&d, s);
    let hub = s.hub.filter(|h| h.diameter > 0.0 && h.length > 0.0 && s.kind.has_bore());
    if s.kind.has_bore() && bore_extent(&s.bore) >= min_section_radius(s, &d) * 0.98 {
        return invalid(format!("bore (with keyway) does not fit inside the root diameter {:.3} mm", 2.0 * min_section_radius(s, &d)));
    }
    let w = s.face_width;
    let body = match s.kind {
        GearType::WormWheel => super::worm_wheel::hobbed_worm_wheel(feature, s, tp, hub.is_none())?,
        _ => {
            let region = gear_region(s, hub.is_none())?;
            match s.kind {
                GearType::Spur | GearType::Internal | GearType::Rack => {
                    let none = |_: f64| 0.0;
                    let st = Stack { feature, stations: vec![0.0, w], motion: Motion::Twist(&none), moving: vec![false; region.holes.len() + 1] };
                    stack_solid(&st, &region, tp)?
                }
                GearType::Helical | GearType::Herringbone => {
                    let k = s.hand.sign() * s.helix_angle.tan() / (d.pitch_diameter / 2.0);
                    let herring = s.kind == GearType::Herringbone;
                    let twist = move |z: f64| if herring { k * (w / 2.0 - (z - w / 2.0).abs()) } else { k * z };
                    let total = (k * if herring { w / 2.0 } else { w }).abs();
                    let step = twist_step(d.outside_diameter / 2.0, 0.02);
                    let stations = stations(w, total, step, herring);
                    twisted(feature, &region, stations, &twist, tp)?
                }
                GearType::Bevel => super::bevel_solid::bevel_solid(feature, s, &region, tp)?,
                GearType::Worm => {
                    let lead = d.lead;
                    let k = s.hand.sign() * TAU / lead;
                    let twist = move |z: f64| k * z;
                    let step = twist_step(d.outside_diameter / 2.0, 0.05);
                    twisted(feature, &region, stations(w, (k * w).abs(), step, false), &twist, tp)?
                }
                GearType::WormWheel => unreachable!(),
            }
        }
    };
    match hub {
        Some(h) => add_hub(feature, s, body, h.diameter, h.length, w),
        None => Ok(body),
    }
}

/// Outer loop moves, holes stay (bores are not twisted / scaled).
fn moving_flags(r: &Region2, outer: bool) -> Vec<bool> {
    std::iter::once(outer).chain(r.holes.iter().map(|_| false)).collect()
}

fn twisted(feature: u64, region: &Region2, stations: Vec<f64>, twist: &dyn Fn(f64) -> f64, tp: Tol) -> MResult<Solid> {
    let st = Stack { feature, stations, motion: Motion::Twist(twist), moving: moving_flags(region, true) };
    stack_solid(&st, region, tp)
}

/// Twist step between stations at the current build resolution
/// (`legacy` radians at the default resolution).
pub fn twist_step(radius: f64, legacy: f64) -> f64 {
    cad_kernel::resolution::current().step_for(radius, 2.0 * radius, legacy)
}

/// Station heights over [0, w] with at most `step` radians of twist each;
/// `mid` forces a station at w/2 (herringbone apex).
pub fn stations(w: f64, total_twist: f64, step: f64, mid: bool) -> Vec<f64> {
    let mut n = ((total_twist / step).ceil() as usize).clamp(1, 4000);
    if mid {
        n = n.max(1) * 2;
    }
    (0..=n).map(|i| w * i as f64 / n as f64).collect()
}

fn circle_region(r: f64, src: u64) -> Region2 {
    Region2 { outer: Loop2 { segments: vec![Segment2 { curve: Curve2::Circle { center: DVec2::ZERO, radius: r }, source: src }] }, holes: vec![] }
}

/// Union a hub cylinder on the back (−Z) side, then cut the bore through.
fn add_hub(feature: u64, s: &GearSpec, body: Solid, dia: f64, len: f64, w: f64) -> MResult<Solid> {
    if dia / 2.0 <= bore_extent(&s.bore) {
        return invalid("hub diameter must exceed the bore");
    }
    let (z0, z1) = (body.bbox().min.z, body.bbox().max.z);
    let _ = w;
    let retag = |sol: Solid, base: u32| {
        sol.retagged(|t| match t.role {
            Role::StartCap => FaceTag::new(feature, Role::Side, t.index.max(source::HUB), base + 1),
            Role::EndCap => FaceTag::new(feature, Role::Side, t.index.max(source::HUB), base + 2),
            _ => t,
        })
    };
    let hub = cad_kernel::extrude(feature, &Plane::XY, &[circle_region(dia / 2.0, source::HUB)], DVec3::Z, z0 - len, z0 + 0.5 * (z1 - z0), 0.0)?;
    let mut acc = cad_kernel::boolean(&body, &retag(hub, 0), BoolOp::Union)?;
    if let Some(l) = bore_loop(&s.bore)? {
        let tool = cad_kernel::extrude(feature, &Plane::XY, &[Region2 { outer: l, holes: vec![] }], DVec3::Z, z0 - len - 1.0, z1 + 1.0, 0.0)?;
        let tool = tool.retagged(|t| match t.role {
            Role::StartCap | Role::EndCap => FaceTag::new(feature, Role::Side, source::BORE, 100 + t.role as u32),
            _ => t,
        });
        acc = cad_kernel::boolean(&acc, &tool, BoolOp::Difference)?;
    }
    Ok(acc)
}
