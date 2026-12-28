//! Fillets and chamfers via exact per-chain tool solids.
//!
//! For every selected edge the tangent-continuous chain is collected and a
//! tool is swept along it: the cross-section at each station is computed
//! from the two adjacent faces' exact normals (rolling ball for fillets,
//! planar cut for chamfers), optionally with a radius varying along the
//! chain. Convex edges subtract the tool, concave edges add it.
//!
//! Corners where three convex filleted (chamfered) edges meet get a vertex
//! blend ([`corner`]): the edge tools stop at setback stations and a corner
//! piece (sphere patch for equal radii, radial fill otherwise) closes the
//! gap; all pieces of a connected network are concatenated into one closed
//! tool and subtracted with a single boolean. Other open chain ends are
//! extended when the extension stays outside (convex) / inside (concave)
//! the body, so tools meeting at two-edge corners overlap (mitre).

pub mod chamfer;
mod corner;
mod orient;
mod patch;
mod section;
mod setback;
mod station;
mod tool;
pub mod variable;

use crate::error::{invalid, KResult, KernelError};
use crate::ops::boolean::boolean;
use crate::query::inside::point_inside;
use crate::solid::{FaceDef, Solid};
use cad_core::{DVec3, EdgeTag, Role, UnionFind};
use cad_mesh::{BoolOp, Mesh};
use corner::{corner_piece, CornerEnd, CornerPiece};
pub(crate) use section::Profile;
use station::{build_chain, Chain};
use tool::{arc_segments, build_tool, ToolPiece, ToolSpec};
pub use variable::{fillet_with, FilletSpec};

/// Round the given edges (tangent chains are followed) with `radius`.
pub fn fillet(s: &Solid, feature: u64, edges: &[EdgeTag], radius: f64) -> KResult<Solid> {
    if !radius.is_finite() || radius <= 0.0 {
        return invalid("fillet radius must be positive");
    }
    apply_edge_tools(s, feature, edges, Role::Fillet, &|_, _| Ok(Profile::Round(radius)), 1.0)
}

/// Collect chains for the selected edges (deterministic order).
fn collect_chains(s: &Solid, edges: &[EdgeTag]) -> KResult<Vec<Chain>> {
    if edges.is_empty() {
        return invalid("no edges selected");
    }
    let mut idx = Vec::new();
    for t in edges {
        idx.push(s.edge_index(*t).ok_or_else(|| KernelError::MissingReference(format!("edge {t:?}")))?);
    }
    idx.sort_by_key(|&i| s.edges[i].tag);
    let mut chains: Vec<Chain> = Vec::new();
    for e in idx {
        if !chains.iter().any(|c| c.edges.contains(&e)) {
            chains.push(build_chain(s, e));
        }
    }
    Ok(chains)
}

fn chain_profiles(chain: &Chain, profile_at: &dyn Fn(&Chain, &station::Station) -> KResult<Profile>) -> KResult<Vec<Profile>> {
    chain.stations.iter().map(|st| profile_at(chain, st)).collect()
}

fn max_arc_segs(size: f64, chains: &[Chain], profiles: &[Vec<Profile>]) -> usize {
    chains
        .iter()
        .zip(profiles)
        .flat_map(|(c, ps)| {
            c.stations.iter().zip(ps).map(|(st, p)| match p {
                Profile::Round(r) => arc_segments(size, *r, st.angle()),
                Profile::Flat(..) => 1,
            })
        })
        .max()
        .unwrap_or(2)
}

#[allow(clippy::too_many_arguments)]
fn build_chain_tools(
    s: &Solid,
    chains: &[Chain],
    profiles: &[Vec<Profile>],
    open: &[[bool; 2]],
    feature: u64,
    role: Role,
    segs: usize,
    delta: f64,
    size: f64,
) -> KResult<Vec<ToolPiece>> {
    let mut out = Vec::with_capacity(chains.len());
    for (ci, chain) in chains.iter().enumerate() {
        let convex = chain.stations[0].convex();
        let (prof_s, prof_e) = (profiles[ci][0], *profiles[ci].last().unwrap());
        let ext_len = |p: Profile| p.size() * 1.4 + size * 1e-4;
        let ext = if chain.closed {
            (0.0, 0.0)
        } else {
            (
                if open[ci][0] { 0.0 } else { end_extension(s, chain, prof_s, convex, false, ext_len(prof_s)) },
                if open[ci][1] { 0.0 } else { end_extension(s, chain, prof_e, convex, true, ext_len(prof_e)) },
            )
        };
        let spec = ToolSpec { feature, role, profiles: profiles[ci].clone(), ext, open: open[ci], segs, delta };
        out.push(build_tool(s, chain, &spec)?);
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn build_corner_blends(
    s: &Solid,
    chains: &[Chain],
    profiles: &[Vec<Profile>],
    tools: &[ToolPiece],
    corners: &[setback::CornerPlan],
    delta: f64,
    feature: u64,
    role: Role,
) -> KResult<(UnionFind, Vec<(usize, CornerPiece)>)> {
    let mut uf = UnionFind::new(chains.len());
    let mut blends = Vec::with_capacity(corners.len());
    for c in corners {
        let ends: Vec<CornerEnd> = c
            .ends
            .iter()
            .map(|&(ci, at_end, _)| {
                let (sec, centre): (Vec<DVec3>, DVec3) = tools[ci].end_sections[at_end as usize].clone();
                let st = if at_end { *chains[ci].stations.last().unwrap() } else { chains[ci].stations[0] };
                let profile = if at_end { *profiles[ci].last().unwrap() } else { profiles[ci][0] };
                CornerEnd { sec, centre, station: st, profile, edge_hash: s.edges[st.edge].tag.hash64() }
            })
            .collect();
        let piece = corner_piece(s, s.vertices[c.vertex], &ends, delta, feature, role)
            .ok_or_else(|| KernelError::Failed("corner blend could not be built".into()))?;
        let g0 = c.ends[0].0;
        for &(ci, _, _) in &c.ends[1..] {
            uf.union(g0 as u32, ci as u32);
        }
        blends.push((g0, piece));
    }
    Ok((uf, blends))
}

/// Shared driver for fillets and chamfers. `profile_at(chain, station)` gives the
/// section profile at each station; `setback` (≥ 1) scales the
/// corner setback distances (larger = smoother, wider corner blends).
pub(crate) fn apply_edge_tools(
    s: &Solid,
    feature: u64,
    edges: &[EdgeTag],
    role: Role,
    profile_at: &dyn Fn(&Chain, &station::Station) -> KResult<Profile>,
    setback: f64,
) -> KResult<Solid> {
    let mut chains = collect_chains(s, edges)?;
    let mut profiles: Vec<Vec<Profile>> = chains.iter().map(|c| chain_profiles(c, profile_at)).collect::<KResult<_>>()?;
    for chain in &chains {
        let convex = chain.stations[0].convex();
        if chain.stations.iter().any(|st| st.convex() != convex) {
            return Err(KernelError::Failed("edge chain mixes convex and concave edges".into()));
        }
    }
    let size = s.bbox().diagonal();
    let max_size = profiles.iter().flatten().map(|p| p.size()).fold(0.0, f64::max);
    let delta = max_size * 0.3 + size * 1e-5;
    let segs = max_arc_segs(size, &chains, &profiles);
    let corners = setback::plan_corners(s, &chains, &profiles, setback.max(1.0));
    let mut open = vec![[false; 2]; chains.len()];
    for c in &corners {
        for &(ci, at_end, d) in &c.ends {
            chains[ci].trim(s, at_end, d);
            open[ci][at_end as usize] = true;
        }
    }
    profiles = chains.iter().map(|c| chain_profiles(c, profile_at)).collect::<KResult<_>>()?;
    let tools = build_chain_tools(s, &chains, &profiles, &open, feature, role, segs, delta, size)?;
    let (mut uf, corner_pieces) = build_corner_blends(s, &chains, &profiles, &tools, &corners, delta, feature, role)?;

    let roots: Vec<u32> = (0..chains.len()).map(|i| uf.find(i as u32)).collect();
    let mut order = roots.clone();
    order.sort_unstable();
    order.dedup();
    let mut cur = s.clone();
    for root in order {
        let mut defs: Vec<FaceDef> = Vec::new();
        let mut mesh = Mesh::new();
        for (ci, piece) in tools.iter().enumerate() {
            if roots[ci] == root {
                append(&mut defs, &mut mesh, &piece.defs, &piece.mesh);
            }
        }
        for (g, cp) in &corner_pieces {
            if uf.find(*g as u32) == root {
                append(&mut defs, &mut mesh, &cp.defs, &cp.mesh);
            }
        }
        let rep = roots.iter().position(|&r| r == root).unwrap_or(0);
        let tool = Solid::from_parts(defs, mesh)?;
        if !crate::query::check::is_watertight(&tool.mesh) {
            return Err(KernelError::Failed(format!("{role:?} tool is not closed")));
        }
        let op = if chains[rep].stations[0].convex() { BoolOp::Difference } else { BoolOp::Union };
        cur = boolean(&cur, &tool, op).map_err(|e| KernelError::Failed(format!("{role:?} failed: {e}")))?;
    }
    cur.exact = false;
    Ok(cur)
}

fn append(defs: &mut Vec<FaceDef>, mesh: &mut Mesh, d: &[FaceDef], m: &Mesh) {
    let off_f = defs.len() as u32;
    defs.extend_from_slice(d);
    mesh.append_with_face_offset(m, off_f);
}

/// Extension length at one end of an open chain: extend when the tool
/// region just beyond the end lies outside (convex) / inside (concave) the
/// body.
fn end_extension(s: &Solid, chain: &Chain, prof: Profile, convex: bool, at_end: bool, len: f64) -> f64 {
    let st = if at_end { *chain.stations.last().unwrap() } else { chain.stations[0] };
    let b = (st.t_l + st.t_r).normalize();
    let half = st.angle() / 2.0;
    let depth = match prof {
        Profile::Round(r) => r * (1.0 / half.sin() - 1.0),
        Profile::Flat(dl, dr) => ((st.t_l * dl + st.t_r * dr) * 0.5).dot(b),
    };
    let out = if at_end { st.d } else { -st.d };
    let q = st.p + b * (depth * 0.5) + out * (prof.size() * 0.3);
    let inside = point_inside(&s.mesh, q);
    if inside != convex { len } else { 0.0 }
}
#[cfg(test)]
mod tests;
