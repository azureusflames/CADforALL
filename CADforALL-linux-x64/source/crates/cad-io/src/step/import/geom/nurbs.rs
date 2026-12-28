//! Rational B-spline curve and surface evaluation (Piegl & Tiller).

use cad_core::{DVec3, DVec4};

/// Find the knot span index for parameter `t` (clamped to the domain).
pub fn find_span(n_cp: usize, p: usize, knots: &[f64], t: f64) -> usize {
    let n = n_cp - 1;
    if t >= knots[n + 1] {
        return n;
    }
    if t <= knots[p] {
        return p;
    }
    let (mut lo, mut hi) = (p, n + 1);
    let mut mid = (lo + hi) / 2;
    while t < knots[mid] || t >= knots[mid + 1] {
        if t < knots[mid] { hi = mid } else { lo = mid }
        mid = (lo + hi) / 2;
        if hi - lo <= 1 {
            return lo;
        }
    }
    mid
}

/// Non-zero basis functions N[span-p..=span] at t.
pub fn basis(span: usize, t: f64, p: usize, knots: &[f64]) -> Vec<f64> {
    let mut n = vec![0.0; p + 1];
    let mut left = vec![0.0; p + 1];
    let mut right = vec![0.0; p + 1];
    n[0] = 1.0;
    for j in 1..=p {
        left[j] = t - knots[span + 1 - j];
        right[j] = knots[span + j] - t;
        let mut saved = 0.0;
        for r in 0..j {
            let den = right[r + 1] + left[j - r];
            let tmp = if den.abs() < 1e-300 { 0.0 } else { n[r] / den };
            n[r] = saved + right[r + 1] * tmp;
            saved = left[j - r] * tmp;
        }
        n[j] = saved;
    }
    n
}

/// A (rational) B-spline curve; `cp.w` holds the weight, xyz are *not* premultiplied.
#[derive(Clone, Debug, PartialEq)]
pub struct NurbsCurve {
    pub degree: usize,
    pub cp: Vec<DVec4>,
    pub knots: Vec<f64>,
}

impl NurbsCurve {
    /// Validate the knot vector length / monotonicity.
    pub fn new(degree: usize, cp: Vec<DVec4>, knots: Vec<f64>) -> Option<Self> {
        let ok = degree >= 1
            && cp.len() > degree
            && knots.len() == cp.len() + degree + 1
            && knots.windows(2).all(|w| w[1] >= w[0])
            && knots[degree] < knots[cp.len()]
            && cp.iter().all(|c| c.is_finite() && c.w > 0.0);
        ok.then_some(NurbsCurve { degree, cp, knots })
    }
    pub fn range(&self) -> (f64, f64) {
        (self.knots[self.degree], self.knots[self.cp.len()])
    }
    pub fn eval(&self, t: f64) -> DVec3 {
        let (a, b) = self.range();
        let t = t.clamp(a, b);
        let p = self.degree;
        let span = find_span(self.cp.len(), p, &self.knots, t);
        let n = basis(span, t, p, &self.knots);
        let mut acc = DVec4::ZERO;
        for (j, nj) in n.iter().enumerate() {
            let c = self.cp[span - p + j];
            acc += DVec4::new(c.x * c.w, c.y * c.w, c.z * c.w, c.w) * *nj;
        }
        if acc.w.abs() < 1e-300 { DVec3::ZERO } else { acc.truncate() / acc.w }
    }
}

/// A (rational) B-spline surface; `cp[i][j]` with i along u, j along v.
#[derive(Clone, Debug, PartialEq)]
pub struct NurbsSurface {
    pub du: usize,
    pub dv: usize,
    pub cp: Vec<Vec<DVec4>>,
    pub ku: Vec<f64>,
    pub kv: Vec<f64>,
}

impl NurbsSurface {
    pub fn new(du: usize, dv: usize, cp: Vec<Vec<DVec4>>, ku: Vec<f64>, kv: Vec<f64>) -> Option<Self> {
        let nu = cp.len();
        let nv = cp.first().map(|r| r.len()).unwrap_or(0);
        let ok = du >= 1
            && dv >= 1
            && nu > du
            && nv > dv
            && cp.iter().all(|r| r.len() == nv && r.iter().all(|c| c.is_finite() && c.w > 0.0))
            && ku.len() == nu + du + 1
            && kv.len() == nv + dv + 1
            && ku.windows(2).all(|w| w[1] >= w[0])
            && kv.windows(2).all(|w| w[1] >= w[0])
            && ku[du] < ku[nu]
            && kv[dv] < kv[nv];
        ok.then_some(NurbsSurface { du, dv, cp, ku, kv })
    }
    pub fn range_u(&self) -> (f64, f64) {
        (self.ku[self.du], self.ku[self.cp.len()])
    }
    pub fn range_v(&self) -> (f64, f64) {
        (self.kv[self.dv], self.kv[self.cp[0].len()])
    }
    pub fn eval(&self, u: f64, v: f64) -> DVec3 {
        let ((u0, u1), (v0, v1)) = (self.range_u(), self.range_v());
        let (u, v) = (u.clamp(u0, u1), v.clamp(v0, v1));
        let (nu, nv) = (self.cp.len(), self.cp[0].len());
        let su = find_span(nu, self.du, &self.ku, u);
        let sv = find_span(nv, self.dv, &self.kv, v);
        let bu = basis(su, u, self.du, &self.ku);
        let bv = basis(sv, v, self.dv, &self.kv);
        let mut acc = DVec4::ZERO;
        for (i, ni) in bu.iter().enumerate() {
            let row = &self.cp[su - self.du + i];
            for (j, nj) in bv.iter().enumerate() {
                let c = row[sv - self.dv + j];
                acc += DVec4::new(c.x * c.w, c.y * c.w, c.z * c.w, c.w) * (ni * nj);
            }
        }
        if acc.w.abs() < 1e-300 { DVec3::ZERO } else { acc.truncate() / acc.w }
    }
}

/// Expand (multiplicities, distinct knots) and repair common off-by-two
/// knot vectors (missing end knots).
pub fn expand_knots(mults: &[i64], knots: &[f64], n_cp: usize, degree: usize) -> Option<Vec<f64>> {
    if degree < 1 || n_cp <= degree || n_cp > 100_000 || degree > 1000 {
        return None;
    }
    if mults.len() != knots.len() || mults.iter().any(|&m| !(0..=1000).contains(&m)) {
        return None;
    }
    let want = n_cp.checked_add(degree)?.checked_add(1)?;
    let mut k: Vec<f64> = Vec::with_capacity(want);
    for (m, v) in mults.iter().zip(knots) {
        if !v.is_finite() || k.len() + (*m as usize) > want + 2 {
            return None;
        }
        for _ in 0..*m {
            k.push(*v);
        }
    }
    if k.len() + 2 == want && !k.is_empty() {
        k.insert(0, k[0]);
        k.push(k[k.len() - 1]);
    }
    (k.len() == want).then_some(k)
}

/// Knot vector for UNIFORM / QUASI_UNIFORM / BEZIER variants.
pub fn generated_knots(kind: &str, n_cp: usize, degree: usize) -> Vec<f64> {
    if degree < 1 || n_cp <= degree || n_cp > 100_000 || degree > 1000 {
        return Vec::new();
    }
    let m = n_cp + degree + 1;
    match kind {
        "UNIFORM" => (0..m).map(|i| i as f64 - degree as f64).collect(),
        _ => {
            // clamped uniform (also Bezier when n_cp == degree + 1)
            let inner = n_cp.saturating_sub(degree); // number of spans
            let mut k = vec![0.0; degree + 1];
            for i in 1..inner {
                k.push(i as f64);
            }
            k.extend(std::iter::repeat_n(inner as f64, degree + 1));
            k
        }
    }
}
