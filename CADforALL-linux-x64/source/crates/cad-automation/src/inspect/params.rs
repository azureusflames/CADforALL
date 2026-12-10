//! Arguments of the inspection commands.

use crate::protocol::args::{BodyRef, Qty};
use serde::Deserialize;
use serde_json::Value;

/// Settings shared by the print commands (all optional; defaults: +Z, 45°,
/// 0.8 mm walls, Ø2 mm holes/pins, 220×220×250 mm bed, PLA 1.24 g/cm³, 1.75 mm).
macro_rules! print_args {
    ($(#[$m:meta])* $name:ident { $($(#[$fm:meta])* $f:ident : $t:ty),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            #[serde(default)]
            pub bodies: Option<Vec<BodyRef>>,
            /// "+Z" (default), "-X", … or [x, y, z]: the printer's up direction.
            #[serde(default)]
            pub build_direction: Option<Value>,
            /// Degrees from vertical (default 45).
            #[serde(default)]
            pub overhang_angle: Option<f64>,
            #[serde(default)]
            pub min_wall: Option<Qty>,
            #[serde(default)]
            pub min_hole: Option<Qty>,
            #[serde(default)]
            pub min_pin: Option<Qty>,
            /// Build volume [x, y, z] in document units.
            #[serde(default)]
            pub bed: Option<[f64; 3]>,
            /// g/cm³
            #[serde(default)]
            pub density: Option<f64>,
            /// mm
            #[serde(default)]
            pub filament_diameter: Option<f64>,
            $($(#[$fm])* #[serde(default)] pub $f: $t,)*
        }
    };
}

print_args!(PrintCheck {});
print_args!(SuggestOrientation {
    /// Apply candidate number `apply` (1 = best).
    apply: Option<usize>,
    /// When applying: rotate the parts with Transform features (default true);
    /// false only reports the build direction to use.
    rotate: Option<bool>,
});
print_args!(SplitForBed {
    /// Create the Split-for-print feature (default true).
    apply: Option<bool>,
    /// true / {diameter, length, clearance, per_island, pins}: alignment dowels.
    dowels: Option<Value>,
});
