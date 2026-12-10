//! Tessellation tolerances.

use cad_core::{DEFAULT_ANGLE_TOL, DEFAULT_CHORD_TOL};

/// Chord / angle tolerances used when sampling curves and surfaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TessParams {
    pub chord_tol: f64,
    pub angle_tol: f64,
}

impl Default for TessParams {
    fn default() -> Self {
        TessParams { chord_tol: DEFAULT_CHORD_TOL, angle_tol: DEFAULT_ANGLE_TOL }
    }
}

impl TessParams {
    /// Tolerances for a feature of characteristic size `size` (mm) at the
    /// thread's current build [`crate::resolution::Resolution`] (legacy
    /// default: chord ~ size / 2000 but at least 0.01 mm, angle 0.1 rad).
    ///
    /// Outside legacy mode the requested chord tolerance is a bound on the
    /// *surface* deviation: on doubly curved faces (spheres, tori, revolved
    /// arcs) a triangle's centre sags in both parameter directions, so
    /// curves are sampled at half the tolerance.
    pub fn for_size(size: f64) -> TessParams {
        let r = crate::resolution::current();
        let c = r.chord_for(size);
        let chord_tol = if r.is_legacy() { c } else { (0.5 * c).max(crate::resolution::MIN_CHORD_TOL * 0.5) };
        TessParams { chord_tol, angle_tol: r.angle_tol }
    }
    /// Number of segments for an arc.
    pub fn arc_segments(&self, radius: f64, sweep: f64) -> usize {
        cad_geom::sampling::segments_for_arc(radius, sweep, self.chord_tol, self.angle_tol)
    }
}
