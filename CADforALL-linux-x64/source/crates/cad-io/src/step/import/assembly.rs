//! Product structure: which solids appear where (assemblies, mapped items).

use super::build::Builder;
use super::topology::is_solid_kind;
use super::units::{rep_units, Units};
use crate::step::parser::{Entity, Value};
use cad_core::{DMat4, KeyedUnionFind};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub struct Instance {
    pub solid: u64,
    pub transform: DMat4,
    pub name: String,
    pub units: Units,
}

fn rep_items(e: &Entity) -> Option<&[Value]> {
    let args = if e.is_complex() { e.part("REPRESENTATION").or_else(|| e.part("SHAPE_REPRESENTATION"))? } else { e.args() };
    if !e.kind().ends_with("REPRESENTATION") && !e.has("REPRESENTATION") {
        return None;
    }
    args.get(1)?.as_list()
}

fn placement_in_rep(b: &Builder, rep_id: u64, v: Option<&Value>) -> DMat4 {
    let rb = b.with_units(rep_units(b.f, rep_id).unwrap_or(b.u));
    rb.placement(v).map(|f| f.matrix()).unwrap_or(DMat4::IDENTITY)
}

/// PRODUCT name of a PRODUCT_DEFINITION.
fn product_name(b: &Builder, pd: u64) -> Option<String> {
    let pd = b.f.get(pd)?;
    let pdf = b.get(pd.arg(2))?;
    let p = b.get(pdf.arg(2))?;
    let n = p.arg(1).and_then(|v| v.as_str()).filter(|s| !s.is_empty()).or_else(|| p.arg(0).and_then(|v| v.as_str()))?;
    Some(n.to_string())
}

struct RepGraph {
    uf: KeyedUnionFind<u64>,
    solid_reps: HashMap<u64, Vec<u64>>,
    parents: HashMap<u64, Vec<(u64, DMat4)>>,
    group_name: HashMap<u64, String>,
}

fn build_rep_graph(b: &Builder, ids: &[&u64]) -> RepGraph {
    let f = b.f;
    let mut uf = KeyedUnionFind::new();
    let mut solid_reps: HashMap<u64, Vec<u64>> = HashMap::new();
    let mut edges: Vec<(u64, u64, DMat4)> = Vec::new();
    for &&id in ids {
        let e = &f.entities[&id];
        if let Some(items) = rep_items(e) {
            for it in items.iter().filter_map(|v| b.get(Some(v))) {
                if is_solid_kind(it.kind()) {
                    solid_reps.entry(it.id).or_default().push(e.id);
                } else if it.kind() == "MAPPED_ITEM"
                    && let Some(map) = b.get(it.arg(1))
                    && let Some(r) = map.arg(1).and_then(|v| v.as_ref_id())
                {
                    let t = placement_in_rep(b, e.id, it.arg(2)) * placement_in_rep(b, r, map.arg(0)).inverse();
                    edges.push((r, e.id, t));
                }
            }
        }
    }
    let mut pd_rep: HashMap<u64, u64> = HashMap::new();
    for sdr in f.of_kind("SHAPE_DEFINITION_REPRESENTATION") {
        let pds = b.get(sdr.arg(0));
        if let (Some(pd), Some(rep)) = (pds.and_then(|p| p.arg(2)).and_then(|v| v.as_ref_id()), sdr.arg(1).and_then(|v| v.as_ref_id())) {
            pd_rep.entry(pd).or_insert(rep);
        }
    }
    let mut transformed: Vec<(u64, u64, DMat4, Option<u64>)> = Vec::new();
    for &&id in ids {
        let e = &f.entities[&id];
        let Some(rr) = e.part("REPRESENTATION_RELATIONSHIP").or_else(|| e.part("SHAPE_REPRESENTATION_RELATIONSHIP")) else { continue };
        let (Some(r1), Some(r2)) = (rr.get(2).and_then(|v| v.as_ref_id()), rr.get(3).and_then(|v| v.as_ref_id())) else { continue };
        match e.part("REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION") {
            Some(t) => {
                let m = b
                    .get(t.first())
                    .filter(|x| x.kind() == "ITEM_DEFINED_TRANSFORMATION")
                    .map(|idt| placement_in_rep(b, r2, idt.arg(3)) * placement_in_rep(b, r1, idt.arg(2)).inverse())
                    .unwrap_or(DMat4::IDENTITY);
                transformed.push((r1, r2, m, Some(e.id)));
            }
            None => uf.union(r1, r2),
        }
    }
    let mut nauo_of_rel: HashMap<u64, (u64, u64)> = HashMap::new();
    for cdsr in f.of_kind("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION") {
        let rel = cdsr.arg(0).and_then(|v| v.as_ref_id());
        let nauo = b.get(cdsr.arg(1)).and_then(|pds| b.get(pds.arg(2)));
        if let (Some(rel), Some(n)) = (rel, nauo)
            && let (Some(p), Some(c)) = (n.arg(3).and_then(|v| v.as_ref_id()), n.arg(4).and_then(|v| v.as_ref_id()))
        {
            nauo_of_rel.insert(rel, (p, c));
        }
    }
    for (r1, r2, m, rel) in transformed {
        let swap = rel
            .and_then(|r| nauo_of_rel.get(&r))
            .and_then(|(parent, child)| {
                let (gp, gc) = (pd_rep.get(parent).map(|r| uf.find(*r)), pd_rep.get(child).map(|r| uf.find(*r)));
                let (g1, g2) = (uf.find(r1), uf.find(r2));
                Some(gp? == g1 && gc? == g2 && g1 != g2)
            })
            .unwrap_or(false);
        if swap { edges.push((r2, r1, m.inverse())) } else { edges.push((r1, r2, m)) }
    }
    let mut parents: HashMap<u64, Vec<(u64, DMat4)>> = HashMap::new();
    for (c, p, m) in edges {
        let (gc, gp) = (uf.find(c), uf.find(p));
        if gc != gp {
            parents.entry(gc).or_default().push((gp, m));
        }
    }
    let mut group_name: HashMap<u64, String> = HashMap::new();
    let mut pds: Vec<_> = pd_rep.iter().collect();
    pds.sort();
    for (pd, rep) in pds {
        if let Some(n) = product_name(b, *pd) {
            group_name.entry(uf.find(*rep)).or_insert(n);
        }
    }
    RepGraph { uf, solid_reps, parents, group_name }
}

/// Every placed occurrence of every solid.
pub fn instances(b: &Builder) -> Vec<Instance> {
    let f = b.f;
    let mut ids: Vec<&u64> = f.entities.keys().collect();
    ids.sort();
    let mut g = build_rep_graph(b, &ids);
    let mut out = Vec::new();
    let mut solids: Vec<u64> = f.entities.values().filter(|e| is_solid_kind(e.kind())).map(|e| e.id).collect();
    solids.sort();
    for s in solids {
        let own = f.entities[&s].name().trim();
        let reps = g.solid_reps.get(&s).cloned().unwrap_or_default();
        let groups: HashSet<u64> = reps.iter().map(|r| g.uf.find(*r)).collect();
        let mut groups: Vec<u64> = groups.into_iter().collect();
        groups.sort();
        let base_name = groups
            .iter()
            .find_map(|grp| g.group_name.get(grp).cloned())
            .or_else(|| (!own.is_empty() && own != "NONE").then(|| own.to_string()))
            .unwrap_or_else(|| format!("body{s}"));
        let solid_u = reps.iter().find_map(|&r| rep_units(f, r)).unwrap_or(b.u);
        if groups.is_empty() {
            out.push(Instance { solid: s, transform: DMat4::IDENTITY, name: base_name.clone(), units: solid_u });
        }
        for grp in groups {
            let mut stack = vec![(grp, DMat4::IDENTITY, 0usize)];
            while let Some((node, m, depth)) = stack.pop() {
                match g.parents.get(&node) {
                    Some(ps) if depth < 32 && out.len() < 100_000 => {
                        for (p, t) in ps {
                            stack.push((*p, *t * m, depth + 1));
                        }
                    }
                    _ => out.push(Instance { solid: s, transform: m, name: base_name.clone(), units: solid_u }),
                }
            }
        }
    }
    out
}
