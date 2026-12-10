//! Mapping from instances to rigid solver bodies (6 parameters each).
//!
//! Instances of one rigid group share a body; a body is fixed when any member
//! is fixed. A body's pose delta is `T(c + t) · R(exp(w)) · T(-c)` applied on
//! the left of every member's initial transform, with `c` the body's reference
//! point so rotations happen about the part rather than the world origin.

use crate::assembly::Assembly;
use crate::ids::InstanceId;
use cad_core::{DMat4, DQuat, DVec3};
use std::collections::HashMap;

pub struct BodyMap {
    /// `None` = fixed (not moved by the solver).
    pub body_of: HashMap<InstanceId, Option<usize>>,
    pub initial: HashMap<InstanceId, DMat4>,
    pub centers: Vec<DVec3>,
}

fn find(parent: &mut [usize], i: usize) -> usize {
    let mut r = i;
    while parent[r] != r {
        r = parent[r];
    }
    let mut c = i;
    while parent[c] != r {
        let n = parent[c];
        parent[c] = r;
        c = n;
    }
    r
}

impl BodyMap {
    pub fn build(asm: &Assembly) -> BodyMap {
        let active: Vec<_> = asm.active_instances().collect();
        let idx: HashMap<InstanceId, usize> = active.iter().enumerate().map(|(i, x)| (x.id, i)).collect();
        let mut parent: Vec<usize> = (0..active.len()).collect();
        for g in asm.groups.iter().filter(|g| !g.suppressed) {
            let members: Vec<usize> = g.instances.iter().filter_map(|i| idx.get(i).copied()).collect();
            for w in members.windows(2) {
                let (a, b) = (find(&mut parent, w[0]), find(&mut parent, w[1]));
                parent[a] = b;
            }
        }
        let mut root_fixed: HashMap<usize, bool> = HashMap::new();
        for (i, inst) in active.iter().enumerate() {
            let r = find(&mut parent, i);
            *root_fixed.entry(r).or_insert(false) |= inst.fixed;
        }
        let mut root_body: HashMap<usize, usize> = HashMap::new();
        let mut centers = Vec::new();
        let mut body_of = HashMap::new();
        let mut initial = HashMap::new();
        for (i, inst) in active.iter().enumerate() {
            let r = find(&mut parent, i);
            initial.insert(inst.id, inst.transform);
            let body = if root_fixed[&r] {
                None
            } else {
                Some(*root_body.entry(r).or_insert_with(|| {
                    centers.push(inst.transform.w_axis.truncate());
                    centers.len() - 1
                }))
            };
            body_of.insert(inst.id, body);
        }
        BodyMap { body_of, initial, centers }
    }

    pub fn param_count(&self) -> usize {
        self.centers.len() * 6
    }

    /// Pose deltas for every body from the parameter vector.
    pub fn deltas(&self, x: &[f64]) -> Vec<DMat4> {
        self.centers
            .iter()
            .enumerate()
            .map(|(b, c)| {
                let p = &x[6 * b..6 * b + 6];
                let t = DVec3::new(p[0], p[1], p[2]);
                let w = DVec3::new(p[3], p[4], p[5]);
                DMat4::from_translation(*c + t) * DMat4::from_quat(DQuat::from_scaled_axis(w)) * DMat4::from_translation(-*c)
            })
            .collect()
    }

    /// Current transform of an instance under the given deltas.
    pub fn transform(&self, deltas: &[DMat4], id: InstanceId) -> Option<DMat4> {
        let t0 = *self.initial.get(&id)?;
        Some(match self.body_of.get(&id).copied().flatten() {
            Some(b) => deltas[b] * t0,
            None => t0,
        })
    }
}
