//! Hatch line generation (even-odd fill) for section regions.

use cad_core::DVec2;

/// Parallel lines at `angle` spaced `spacing`, clipped to the even-odd
/// interior of `loops`.
pub fn hatch_lines(loops: &[Vec<DVec2>], angle: f64, spacing: f64) -> Vec<[DVec2; 2]> {
    if spacing <= 0.0 || loops.iter().all(|l| l.len() < 3) {
        return Vec::new();
    }
    let (s, c) = angle.sin_cos();
    // Rotate by -angle so hatch lines become horizontal.
    let rot = |p: DVec2| DVec2::new(p.x * c + p.y * s, -p.x * s + p.y * c);
    let unrot = |p: DVec2| DVec2::new(p.x * c - p.y * s, p.x * s + p.y * c);
    let rl: Vec<Vec<DVec2>> = loops.iter().map(|l| l.iter().map(|p| rot(*p)).collect()).collect();
    let (ymin, ymax) = rl.iter().flatten().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p.y), b.max(p.y)));
    let mut out = Vec::new();
    let mut k = (ymin / spacing).ceil();
    let max_lines = 100_000.0;
    while k * spacing <= ymax && k < (ymin / spacing).ceil() + max_lines {
        let y = k * spacing;
        let mut xs: Vec<f64> = Vec::new();
        for l in &rl {
            for i in 0..l.len() {
                let (a, b) = (l[i], l[(i + 1) % l.len()]);
                if (a.y > y) != (b.y > y) {
                    xs.push(a.x + (y - a.y) * (b.x - a.x) / (b.y - a.y));
                }
            }
        }
        xs.sort_by(f64::total_cmp);
        for pair in xs.as_chunks::<2>().0 {
            if pair[1] - pair[0] > 1e-12 {
                out.push([unrot(DVec2::new(pair[0], y)), unrot(DVec2::new(pair[1], y))]);
            }
        }
        k += 1.0;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn horizontal_hatch_in_square() {
        let sq = vec![DVec2::new(0.0, 0.0), DVec2::new(10.0, 0.0), DVec2::new(10.0, 10.0), DVec2::new(0.0, 10.0)];
        let l = hatch_lines(&[sq], 0.0, 1.0);
        assert!(l.len() >= 9);
        assert!(l.iter().all(|s| ((s[1] - s[0]).length() - 10.0).abs() < 1e-9));
    }
}
