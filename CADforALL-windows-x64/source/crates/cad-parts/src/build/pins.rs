//! ISO 8734 dowel pins (chamfered both ends; the standard's crowned end is
//! modelled as a chamfer too).

use super::shapes::{self, Profile};
use super::unknown_size;
use crate::catalog::PartSpec;
use crate::error::{invalid, PResult};
use crate::tables::misc::{PinRow, ISO8734};
use cad_kernel::Solid;

pub fn row(spec: &PartSpec) -> PResult<PinRow> {
    ISO8734.iter().copied().find(|r| r.size.eq_ignore_ascii_case(spec.size.trim())).map_or_else(|| unknown_size(spec), Ok)
}

/// Pin from z = 0 down to z = −l.
pub fn build(feature: u64, spec: &PartSpec) -> PResult<Solid> {
    let r = row(spec)?;
    let l = spec.length;
    let c = r.c.min(0.3 * l);
    if l <= 2.0 * c {
        return invalid("pin too short");
    }
    let rd = r.d / 2.0;
    let p = Profile::start(0.0, 0.0).line(rd - c, 0.0).line(rd, -c).line(rd, -l + c).line(rd - c, -l).line(0.0, -l);
    shapes::revolve(feature, p)
}
