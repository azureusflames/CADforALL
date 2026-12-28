//! The residual system: parameters, equation blocks, residual vector and
//! finite-difference Jacobian.

use super::residual;
use super::view::View;
use crate::error::SketchResult;
use crate::model::{Geometry, ParamKey, Sketch};
use nalgebra::{DMatrix, DVector};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BlockKind {
    Constraint(u64),
    ArcRadius(u64),
}

/// A group of residual rows produced by one constraint (or implicit equation).
#[derive(Clone, Debug)]
pub(crate) struct Block {
    pub kind: BlockKind,
    /// Parameter indices the rows depend on.
    pub deps: Vec<usize>,
    pub rows: usize,
}

pub(crate) struct System {
    pub keys: Vec<ParamKey>,
    pub index: HashMap<ParamKey, usize>,
    /// Normalised parameter values (divided by `scale`).
    pub x: Vec<f64>,
    pub fixed: Vec<bool>,
    pub scale: f64,
    pub blocks: Vec<Block>,
    /// Constraints that could not be evaluated (bad references / unsupported types).
    pub invalid: Vec<u64>,
}

const FD_STEP: f64 = 1e-7;

impl System {
    pub fn build(sk: &Sketch) -> System {
        let mut scale = sk.characteristic_size();
        for c in sk.constraints.values() {
            if let Some(d) = &c.dimension
                && !c.kind.is_angular()
                && d.value.is_finite()
            {
                scale = scale.max(d.value.abs());
            }
        }
        let mut external: HashSet<u64> = HashSet::new();
        for e in sk.entities.values().filter(|e| e.external) {
            external.insert(e.id);
            external.extend(e.geom.point_refs());
        }
        let mut keys = Vec::new();
        for id in sk.entities.keys() {
            keys.extend(sk.own_params(*id));
        }
        let index: HashMap<ParamKey, usize> = keys.iter().enumerate().map(|(i, k)| (*k, i)).collect();
        let x = keys.iter().map(|k| sk.param_value(*k) / scale).collect();
        let fixed = keys.iter().map(|k| external.contains(&k.entity)).collect();
        let mut sys = System { keys, index, x, fixed, scale, blocks: Vec::new(), invalid: Vec::new() };
        sys.build_blocks(sk);
        sys
    }

    fn deps_of(&self, sk: &Sketch, ids: &[u64]) -> Vec<usize> {
        let mut deps = Vec::new();
        for id in ids {
            for k in sk.deep_params(*id) {
                if let Some(i) = self.index.get(&k)
                    && !deps.contains(i)
                {
                    deps.push(*i);
                }
            }
        }
        deps
    }

    fn build_blocks(&mut self, sk: &Sketch) {
        let mut blocks = Vec::new();
        for e in sk.entities.values() {
            if matches!(e.geom, Geometry::Arc { .. }) {
                blocks.push(Block { kind: BlockKind::ArcRadius(e.id), deps: self.deps_of(sk, &[e.id]), rows: 1 });
            }
        }
        for c in sk.constraints.values().filter(|c| !c.is_driven()) {
            let deps = self.deps_of(sk, &c.kind.refs());
            let mut b = Block { kind: BlockKind::Constraint(c.id), deps, rows: 0 };
            let mut out = Vec::new();
            match self.eval_block(sk, &b, &self.x, &mut out) {
                Ok(()) if out.iter().all(|v| v.is_finite()) => {
                    b.rows = out.len();
                    blocks.push(b);
                }
                _ => self.invalid.push(c.id),
            }
        }
        self.blocks = blocks;
    }

    pub fn view<'a>(&'a self, sk: &'a Sketch, x: &'a [f64]) -> View<'a> {
        View { sk, index: &self.index, x, x_ref: x, inv_scale: 1.0 / self.scale }
    }

    pub fn view_with_ref<'a>(&'a self, sk: &'a Sketch, x: &'a [f64], x_ref: &'a [f64]) -> View<'a> {
        View { sk, index: &self.index, x, x_ref, inv_scale: 1.0 / self.scale }
    }

    pub fn eval_block(&self, sk: &Sketch, b: &Block, x: &[f64], out: &mut Vec<f64>) -> SketchResult<()> {
        self.eval_block_ref(sk, b, x, x, out)
    }

    pub fn eval_block_ref(&self, sk: &Sketch, b: &Block, x: &[f64], x_ref: &[f64], out: &mut Vec<f64>) -> SketchResult<()> {
        let v = self.view_with_ref(sk, x, x_ref);
        match b.kind {
            BlockKind::ArcRadius(id) => residual::arc_radius(&v, id, out),
            BlockKind::Constraint(id) => {
                let c = &sk.constraints[&id];
                let value = c.dimension.as_ref().map_or(0.0, |d| d.value);
                residual::eval(&c.kind, value, &v, out)
            }
        }
    }

    /// Residual vector of the given blocks.
    pub fn residuals(&self, sk: &Sketch, blocks: &[usize], x: &[f64]) -> DVector<f64> {
        let mut out = Vec::new();
        for &bi in blocks {
            let b = &self.blocks[bi];
            let start = out.len();
            if self.eval_block(sk, b, x, &mut out).is_err() || out.len() != start + b.rows {
                out.truncate(start);
                out.extend(std::iter::repeat_n(0.0, b.rows));
            }
        }
        DVector::from_vec(out)
    }

    /// Central-difference Jacobian of `blocks` with respect to parameter columns `cols`.
    pub fn jacobian(&self, sk: &Sketch, blocks: &[usize], cols: &[usize], x: &[f64]) -> DMatrix<f64> {
        let rows: usize = blocks.iter().map(|b| self.blocks[*b].rows).sum();
        let col_of: HashMap<usize, usize> = cols.iter().enumerate().map(|(j, p)| (*p, j)).collect();
        let mut jac = DMatrix::zeros(rows, cols.len());
        let mut xs = x.to_vec();
        let mut row = 0;
        let (mut fp, mut fm) = (Vec::new(), Vec::new());
        for &bi in blocks {
            let b = &self.blocks[bi];
            for &p in &b.deps {
                let Some(&j) = col_of.get(&p) else { continue };
                let orig = xs[p];
                let h = FD_STEP * orig.abs().max(1.0);
                fp.clear();
                fm.clear();
                xs[p] = orig + h;
                let okp = self.eval_block_ref(sk, b, &xs, x, &mut fp).is_ok();
                xs[p] = orig - h;
                let okm = self.eval_block_ref(sk, b, &xs, x, &mut fm).is_ok();
                xs[p] = orig;
                if okp && okm && fp.len() == b.rows && fm.len() == b.rows {
                    for r in 0..b.rows {
                        jac[(row + r, j)] = (fp[r] - fm[r]) / (2.0 * h);
                    }
                }
            }
            row += b.rows;
        }
        jac
    }

    /// Constraint id of each residual row of `blocks` (None for implicit rows).
    pub fn row_owners(&self, blocks: &[usize]) -> Vec<Option<u64>> {
        let mut out = Vec::new();
        for &bi in blocks {
            let b = &self.blocks[bi];
            let owner = match b.kind {
                BlockKind::Constraint(id) => Some(id),
                BlockKind::ArcRadius(_) => None,
            };
            out.extend(std::iter::repeat_n(owner, b.rows));
        }
        out
    }
}
