//! Small 2D polygon helpers.

use cad_core::DVec2;

/// Signed area (CCW positive).
pub fn loop_area(l: &[DVec2]) -> f64 {
    let n = l.len();
    (0..n).map(|i| l[i].perp_dot(l[(i + 1) % n])).sum::<f64>() * 0.5
}

/// Crossing-number point-in-polygon test.
pub fn point_in_loop(p: DVec2, l: &[DVec2]) -> bool {
    let n = l.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (l[i], l[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
            if x > p.x {
                inside = !inside;
            }
        }
    }
    inside
}

/// Even-odd test over several loops.
pub fn point_in_loops(p: DVec2, loops: &[Vec<DVec2>]) -> bool {
    loops.iter().filter(|l| point_in_loop(p, l)).count() % 2 == 1
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn square_with_hole() {
        let sq = |h: f64| vec![DVec2::new(-h, -h), DVec2::new(h, -h), DVec2::new(h, h), DVec2::new(-h, h)];
        assert_eq!(loop_area(&sq(1.0)), 4.0);
        let loops = vec![sq(2.0), sq(1.0)];
        assert!(!point_in_loops(DVec2::ZERO, &loops));
        assert!(point_in_loops(DVec2::new(1.5, 0.0), &loops));
    }
}
