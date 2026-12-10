//! Uniform 2D grid over projected triangles (CSR storage) with segment traversal.

use super::occluders::Tri2;
use cad_core::DVec2;

pub struct Grid {
    lo: DVec2,
    cell: DVec2,
    nx: usize,
    ny: usize,
    start: Vec<u32>,
    items: Vec<u32>,
}

impl Grid {
    pub fn build(tris: &[Tri2], pad: f64) -> Grid {
        let mut lo = DVec2::splat(f64::INFINITY);
        let mut hi = DVec2::splat(f64::NEG_INFINITY);
        for t in tris {
            lo = lo.min(t.lo);
            hi = hi.max(t.hi);
        }
        if tris.is_empty() {
            lo = DVec2::ZERO;
            hi = DVec2::ONE;
        }
        lo -= DVec2::splat(pad);
        hi += DVec2::splat(pad);
        let size = (hi - lo).max(DVec2::splat(1e-12));
        let target = (tris.len() as f64 / 2.0).max(1.0);
        let aspect = size.x / size.y;
        let nx = ((target * aspect).sqrt().ceil() as usize).clamp(1, 1024);
        let ny = ((target / aspect).sqrt().ceil() as usize).clamp(1, 1024);
        let mut g = Grid { lo, cell: DVec2::new(size.x / nx as f64, size.y / ny as f64), nx, ny, start: vec![0; nx * ny + 1], items: Vec::new() };
        let ranges: Vec<_> = tris.iter().map(|t| g.cell_range(t.lo - DVec2::splat(pad), t.hi + DVec2::splat(pad))).collect();
        for &(x0, y0, x1, y1) in &ranges {
            for y in y0..=y1 {
                for x in x0..=x1 {
                    g.start[y * nx + x + 1] += 1;
                }
            }
        }
        for c in 0..nx * ny {
            g.start[c + 1] += g.start[c];
        }
        let mut fill = g.start.clone();
        g.items = vec![0; g.start[nx * ny] as usize];
        for (i, r) in ranges.iter().enumerate() {
            let (x0, y0, x1, y1) = *r;
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let c = y * nx + x;
                    g.items[fill[c] as usize] = i as u32;
                    fill[c] += 1;
                }
            }
        }
        g
    }

    fn coord(&self, p: DVec2) -> (usize, usize) {
        let q = (p - self.lo) / self.cell;
        let cx = (q.x.floor().max(0.0) as usize).min(self.nx - 1);
        let cy = (q.y.floor().max(0.0) as usize).min(self.ny - 1);
        (cx, cy)
    }

    fn cell_range(&self, lo: DVec2, hi: DVec2) -> (usize, usize, usize, usize) {
        let (x0, y0) = self.coord(lo);
        let (x1, y1) = self.coord(hi);
        (x0, y0, x1, y1)
    }

    /// Triangles registered in the cell containing `p`.
    pub fn at(&self, p: DVec2) -> &[u32] {
        let (x, y) = self.coord(p);
        let c = y * self.nx + x;
        &self.items[self.start[c] as usize..self.start[c + 1] as usize]
    }

    /// Visit every cell crossed by segment a→b (Amanatides–Woo traversal).
    pub fn for_segment(&self, a: DVec2, b: DVec2, mut f: impl FnMut(&[u32])) {
        let hi = self.lo + self.cell * DVec2::new(self.nx as f64, self.ny as f64);
        let Some((a, b)) = clip_segment(a, b, self.lo, hi) else { return };
        let qa = (a - self.lo) / self.cell;
        let qb = (b - self.lo) / self.cell;
        let (mut x, mut y) = self.coord(a);
        let (ex, ey) = self.coord(b);
        let d = qb - qa;
        let step = |v: f64| if v > 0.0 { 1i64 } else { -1 };
        let (sx, sy) = (step(d.x), step(d.y));
        let tdx = if d.x != 0.0 { 1.0 / d.x.abs() } else { f64::INFINITY };
        let tdy = if d.y != 0.0 { 1.0 / d.y.abs() } else { f64::INFINITY };
        let first = |q: f64, i: usize, dv: f64| {
            if dv > 0.0 {
                (i as f64 + 1.0 - q) / dv
            } else if dv < 0.0 {
                (q - i as f64) / -dv
            } else {
                f64::INFINITY
            }
        };
        let mut tmx = first(qa.x, x, d.x);
        let mut tmy = first(qa.y, y, d.y);
        for _ in 0..(self.nx + self.ny + 4) {
            let c = y * self.nx + x;
            f(&self.items[self.start[c] as usize..self.start[c + 1] as usize]);
            if x == ex && y == ey {
                break;
            }
            if tmx < tmy {
                let nx = x as i64 + sx;
                if nx < 0 || nx >= self.nx as i64 {
                    break;
                }
                x = nx as usize;
                tmx += tdx;
            } else {
                let ny = y as i64 + sy;
                if ny < 0 || ny >= self.ny as i64 {
                    break;
                }
                y = ny as usize;
                tmy += tdy;
            }
        }
    }
}

/// Liang–Barsky clip of a segment to a rectangle.
fn clip_segment(a: DVec2, b: DVec2, lo: DVec2, hi: DVec2) -> Option<(DVec2, DVec2)> {
    let d = b - a;
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-d.x, a.x - lo.x), (d.x, hi.x - a.x), (-d.y, a.y - lo.y), (d.y, hi.y - a.y)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
        }
    }
    (t0 <= t1).then(|| (a + d * t0, a + d * t1))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn traversal_visits_triangle_under_segment() {
        let mut tris = Vec::new();
        for i in 0..50 {
            let o = DVec2::new(i as f64, (i % 7) as f64);
            tris.push(Tri2::new([o, o + DVec2::X, o + DVec2::Y], [0.0; 3], 0.0).unwrap());
        }
        let g = Grid::build(&tris, 1e-9);
        let mut seen = std::collections::HashSet::new();
        g.for_segment(DVec2::new(-5.0, 0.2), DVec2::new(60.0, 0.2), |c| seen.extend(c.iter().copied()));
        assert!(seen.contains(&0) && seen.contains(&7) && seen.contains(&49));
    }
}
