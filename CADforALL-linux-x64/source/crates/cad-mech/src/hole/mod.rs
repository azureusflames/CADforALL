//! Holes: clearance (ISO 273 / ASME B18.2.8), tapped (tap-drill tables),
//! counterbore / countersink sizes for screw heads (DIN 974-1, ISO 15065,
//! ASME B18.3), the revolved hole tool solid and drawing callouts.
//!
//! The model's Hole feature (cad-model `FeatureKind::Hole`) resolves a
//! [`HoleSpec`] with [`resolve`], builds one [`build_hole_tool`] per point
//! and subtracts them; tapped holes reuse the thread machinery
//! ([`crate::build::build_thread_tool`]).

mod callout;
mod clearance;
mod heads;
mod spec;
mod tap_drill;
mod tool;

pub use callout::{fmt_len, hole_callout, hole_callout_lines, thread_designation, CalloutDepth, CalloutInput};
pub use clearance::{asme_b18_2_8, clearance_diameter, iso_273, ClearanceRow, FitClass};
pub use heads::{counterbore, countersink, Counterbore, Countersink, ScrewHead};
pub use spec::{is_inch, resolve, Counterdrill, HoleDims, HolePurpose, HoleSpec, HoleType};
pub use tap_drill::tap_drill;
pub use tool::{build_hole_tool, decode_face_index, face_index, hole_profile, part, HoleBottom, HoleTool};
