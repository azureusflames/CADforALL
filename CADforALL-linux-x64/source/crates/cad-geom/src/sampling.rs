//! Shared sampling heuristics.

/// Number of segments needed to approximate an arc of `radius` and `sweep`
/// with chord deviation <= `chord_tol` and per-segment angle <= `angle_tol`.
pub fn segments_for_arc(radius: f64, sweep: f64, chord_tol: f64, angle_tol: f64) -> usize {
    let tol = chord_tol.max(1e-7);
    let by_chord = if radius > tol { 2.0 * (1.0 - tol / radius).clamp(-1.0, 1.0).acos() } else { 1.0 };
    let max_ang = by_chord.min(angle_tol.max(0.005)).max(0.005);
    ((sweep.abs() / max_ang).ceil() as usize).clamp(2, 4096)
}
