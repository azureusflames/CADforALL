//! Build resolution: the chord / angle tolerances every feature builder and
//! boolean tessellates with (ADR-025).
//!
//! The kernel keeps exact surfaces, but each [`crate::Solid`] also carries a
//! watertight tessellation built *once* at construction; that mesh is the
//! basis for booleans, display and mesh exports. Its fineness is set by the
//! [`Resolution`] that is current on the building thread:
//!
//! ```
//! use cad_kernel::resolution::{with_resolution, Resolution};
//! let fine = with_resolution(Resolution::ULTRA, || cad_kernel::primitives::sphere(1, 25.0).unwrap());
//! let normal = cad_kernel::primitives::sphere(1, 25.0).unwrap();
//! assert!(fine.mesh.triangles.len() > 4 * normal.mesh.triangles.len());
//! ```
//!
//! The setting is a thread-local scope (not a parameter of every builder) so
//! that regeneration can wrap a whole feature replay — including builders in
//! other crates (cad-mech gears and threads) — in one resolution, and a
//! background export can regenerate the same document at another resolution
//! on its own thread without touching the interactive one.

use serde::{Deserialize, Serialize};
use std::cell::Cell;

/// Smallest chord tolerance the kernel will use (mm).
pub const MIN_CHORD_TOL: f64 = 0.0005;

/// Chord / angle tolerances. The effective chord tolerance for a feature
/// of characteristic size `s` (bounding-box diagonal, mm) is
/// `clamp(min(s * rel_chord, chord_tol), min_chord, ..)` where a zero
/// `rel_chord` / `chord_tol` means "criterion not used".
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Resolution {
    /// Chord tolerance relative to the feature size (0 = unused).
    pub rel_chord: f64,
    /// Absolute chord tolerance in mm (0 = unused).
    pub chord_tol: f64,
    /// Lower bound of the chord tolerance in mm.
    pub min_chord: f64,
    /// Maximum turning angle per segment (radians).
    pub angle_tol: f64,
}

impl Default for Resolution {
    fn default() -> Self {
        Resolution::NORMAL
    }
}

impl Resolution {
    /// Legacy behaviour (before ADR-025): size / 2000, at least 0.01 mm, 0.1 rad.
    pub const NORMAL: Resolution = Resolution { rel_chord: 5e-4, chord_tol: 0.0, min_chord: 0.01, angle_tol: 0.1 };
    pub const COARSE: Resolution = Resolution { rel_chord: 2e-3, chord_tol: 0.0, min_chord: 0.02, angle_tol: 0.25 };
    pub const FINE: Resolution = Resolution { rel_chord: 2e-4, chord_tol: 0.01, min_chord: 0.002, angle_tol: 0.06 };
    pub const ULTRA: Resolution = Resolution { rel_chord: 5e-5, chord_tol: 0.002, min_chord: MIN_CHORD_TOL, angle_tol: 0.03 };

    /// Absolute tolerances: `chord_mm` governs everywhere (clamped to
    /// [`MIN_CHORD_TOL`]), `angle_rad` caps the turning angle.
    pub fn absolute(chord_mm: f64, angle_rad: f64) -> Resolution {
        let c = if chord_mm.is_finite() { chord_mm.max(MIN_CHORD_TOL) } else { 0.01 };
        let a = if angle_rad.is_finite() { angle_rad.clamp(0.005, 1.0) } else { 0.1 };
        Resolution { rel_chord: 0.0, chord_tol: c, min_chord: MIN_CHORD_TOL, angle_tol: a }
    }

    /// True for the legacy (pre-ADR-025) tolerances; builders with their own
    /// historical tolerances (gears, threads) keep them in this mode.
    pub fn is_legacy(&self) -> bool {
        *self == Resolution::NORMAL
    }

    /// Effective chord tolerance (mm) for a feature of size `size`.
    pub fn chord_for(&self, size: f64) -> f64 {
        let mut c = f64::INFINITY;
        if self.rel_chord > 0.0 && size.is_finite() && size > 0.0 {
            c = size * self.rel_chord;
        }
        if self.chord_tol > 0.0 {
            c = c.min(self.chord_tol);
        }
        if !c.is_finite() {
            c = (size.max(0.0) * Resolution::NORMAL.rel_chord).max(Resolution::NORMAL.min_chord);
        }
        c.max(self.min_chord).max(MIN_CHORD_TOL)
    }

    /// Tolerances for a builder with its own historical tolerances
    /// `legacy` (chord mm, angle rad): unchanged in legacy mode; where this
    /// resolution is finer than [`Resolution::NORMAL`] the finer of the two
    /// is used (the requested chord is always met, never coarser than the
    /// builder's own default), where it is coarser the coarser one.
    pub fn tol_for(&self, size: f64, legacy: (f64, f64)) -> (f64, f64) {
        if self.is_legacy() {
            return legacy;
        }
        let n = Resolution::NORMAL;
        let pick = |mine: f64, normal: f64, leg: f64| if mine <= normal { mine.min(leg) } else { mine.max(leg) };
        (pick(self.chord_for(size), n.chord_for(size), legacy.0), pick(self.angle_tol, n.angle_tol, legacy.1))
    }

    /// Angular step (radians) for sampling a rotation / twist of points at
    /// up to `radius` from the axis, for a builder whose historical step is
    /// `legacy` (same min/max rule as [`Resolution::tol_for`]).
    pub fn step_for(&self, radius: f64, size: f64, legacy: f64) -> f64 {
        if self.is_legacy() {
            return legacy;
        }
        let ang = |r: &Resolution| {
            let c = r.chord_for(size);
            let by_chord = if radius > c { 2.0 * (1.0 - c / radius).acos() } else { 1.0 };
            by_chord.min(r.angle_tol).max(1e-3)
        };
        let (mine, normal) = (ang(self), ang(&Resolution::NORMAL));
        if mine <= normal { mine.min(legacy) } else { mine.max(legacy) }
    }

    /// Approximate ratio of segment counts versus the legacy resolution for
    /// a curve of radius `radius` (used to scale fixed station counts).
    pub fn density_factor(&self, radius: f64, size: f64) -> f64 {
        if self.is_legacy() {
            return 1.0;
        }
        let seg = |chord: f64, ang: f64| cad_geom::sampling::segments_for_arc(radius.max(1e-6), std::f64::consts::TAU, chord, ang) as f64;
        let n = Resolution::NORMAL;
        seg(self.chord_for(size), self.angle_tol) / seg(n.chord_for(size), n.angle_tol)
    }
}

thread_local! {
    static CURRENT: Cell<Resolution> = const { Cell::new(Resolution::NORMAL) };
}

/// The resolution current on this thread (default [`Resolution::NORMAL`]).
pub fn current() -> Resolution {
    CURRENT.with(|c| c.get())
}

struct Restore(Resolution);

impl Drop for Restore {
    fn drop(&mut self) {
        CURRENT.with(|c| c.set(self.0));
    }
}

/// Run `f` with `r` as this thread's build resolution (restored afterwards,
/// also on panic).
pub fn with_resolution<R>(r: Resolution, f: impl FnOnce() -> R) -> R {
    let _restore = Restore(CURRENT.with(|c| c.replace(r)));
    f()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_matches_old_formula() {
        for size in [1.0, 10.0, 86.6, 1000.0] {
            let old = (size * 5e-4f64).max(0.01);
            assert_eq!(Resolution::NORMAL.chord_for(size), old);
        }
    }

    #[test]
    fn presets_are_monotonic() {
        let size = 86.6;
        let c: Vec<f64> = [Resolution::COARSE, Resolution::NORMAL, Resolution::FINE, Resolution::ULTRA].iter().map(|r| r.chord_for(size)).collect();
        assert!(c.windows(2).all(|w| w[0] > w[1]), "{c:?}");
        assert_eq!(Resolution::absolute(0.0001, 0.1).chord_for(size), MIN_CHORD_TOL);
        assert_eq!(Resolution::absolute(0.003, 0.1).chord_for(1e6), 0.003);
    }

    #[test]
    fn scope_restores() {
        assert!(current().is_legacy());
        let r = with_resolution(Resolution::ULTRA, || {
            assert_eq!(current(), Resolution::ULTRA);
            with_resolution(Resolution::COARSE, current)
        });
        assert_eq!(r, Resolution::COARSE);
        assert!(current().is_legacy());
        let _ = std::panic::catch_unwind(|| with_resolution(Resolution::FINE, || panic!("x")));
        assert!(current().is_legacy());
    }
}
