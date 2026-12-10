//! Drawing callouts for holes (ASME Y14.5 / ISO 129 style), e.g.
//! `⌀6.6 THRU, ⌴ ⌀11 ↧ 6.5` or `⌀5 ↧ 15, M6x1.0 - 6H ↧ 12`.

use super::spec::{is_inch, HoleDims, HolePurpose, HoleType};
use crate::thread::ThreadStandard;

/// Depth of the drilled hole for the callout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CalloutDepth {
    Through,
    /// Depth of the full diameter (mm).
    Blind(f64),
}

/// Everything a callout states.
#[derive(Clone, Debug, PartialEq)]
pub struct CalloutInput<'a> {
    /// Number of identical holes (prefix "4X" when > 1).
    pub count: usize,
    pub dims: &'a HoleDims,
    pub depth: CalloutDepth,
    /// Thread length of a tapped hole (None = through / full depth).
    pub tap_depth: Option<f64>,
    /// Unicode symbols (⌀ ⌴ ⌵ ↧) or plain words (Ø, CBORE, CSK, DEEP) for
    /// fonts / PDF exporters without those glyphs.
    pub symbols: bool,
}

/// Format a length: at most 2 decimals, trailing zeros trimmed.
pub fn fmt_len(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

fn fmt_angle(rad: f64) -> String {
    format!("{}°", fmt_len(rad.to_degrees()))
}

/// Thread designation with tolerance class: "M6x1.0 - 6H", "1/4-20 UNC - 2B".
pub fn thread_designation(d: &HoleDims) -> Option<String> {
    let t = d.thread.as_ref()?;
    Some(if is_inch(d.standard) {
        format!("{} {} - 2B", t.name, if d.standard == ThreadStandard::Unc { "UNC" } else { "UNF" })
    } else {
        let p = if (t.pitch * 10.0).fract().abs() < 1e-9 { format!("{:.1}", t.pitch) } else { fmt_len(t.pitch) };
        format!("M{}x{p} - 6H", fmt_len(t.major))
    })
}

/// Callout lines (first line carries the "nX" count prefix).
pub fn hole_callout_lines(c: &CalloutInput) -> Vec<String> {
    let (dia, deep, cbore, csink) = if c.symbols { ("⌀", "↧", "⌴ ", "⌵ ") } else { ("Ø", "DEEP", "CBORE ", "CSK ") };
    let d = c.dims;
    let depth = |v: CalloutDepth| match v {
        CalloutDepth::Through => "THRU".to_string(),
        CalloutDepth::Blind(x) => format!("{deep} {}", fmt_len(x)),
    };
    let mut lines = vec![format!("{dia}{} {}", fmt_len(d.diameter), depth(c.depth))];
    match d.hole_type {
        HoleType::Counterbore => {
            if let Some(b) = d.cbore {
                lines.push(format!("{cbore}{dia}{} {deep} {}", fmt_len(b.diameter), fmt_len(b.depth)));
            }
        }
        HoleType::Countersink => {
            if let Some(s) = d.csink {
                lines.push(format!("{csink}{dia}{} X {}", fmt_len(s.diameter), fmt_angle(s.angle)));
            }
        }
        HoleType::Counterdrill => {
            if let Some(s) = d.cdrill {
                lines.push(format!("{dia}{} {deep} {} X {}", fmt_len(s.diameter), fmt_len(s.depth), fmt_angle(s.angle)));
            }
        }
        HoleType::Simple => {}
    }
    if d.purpose == HolePurpose::Tapped
        && let Some(t) = thread_designation(d)
    {
        let len = match (c.tap_depth, c.depth) {
            (Some(l), _) => depth(CalloutDepth::Blind(l)),
            (None, v) => depth(v),
        };
        lines.push(format!("{t} {len}"));
    }
    if c.count > 1 {
        lines[0] = format!("{}X {}", c.count, lines[0]);
    }
    lines
}

/// One-line callout, parts joined with ", ".
pub fn hole_callout(c: &CalloutInput) -> String {
    hole_callout_lines(c).join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hole::spec::{resolve, HoleSpec};

    fn dims(t: HoleType, p: HolePurpose, size: &str) -> HoleDims {
        resolve(&HoleSpec { hole_type: t, purpose: p, size: size.into(), ..HoleSpec::default() }).unwrap()
    }

    #[test]
    fn counterbore_through() {
        let d = dims(HoleType::Counterbore, HolePurpose::Clearance, "M6");
        let c = CalloutInput { count: 1, dims: &d, depth: CalloutDepth::Through, tap_depth: None, symbols: true };
        assert_eq!(hole_callout(&c), "⌀6.6 THRU, ⌴ ⌀11 ↧ 6.5");
        let c = CalloutInput { symbols: false, count: 4, ..c };
        assert_eq!(hole_callout(&c), "4X Ø6.6 THRU, CBORE Ø11 DEEP 6.5");
    }

    #[test]
    fn tapped_blind() {
        let d = dims(HoleType::Simple, HolePurpose::Tapped, "M6");
        let c = CalloutInput { count: 1, dims: &d, depth: CalloutDepth::Blind(15.0), tap_depth: Some(12.0), symbols: true };
        assert_eq!(hole_callout(&c), "⌀5 ↧ 15, M6x1.0 - 6H ↧ 12");
        let m8 = dims(HoleType::Simple, HolePurpose::Tapped, "M8");
        assert_eq!(thread_designation(&m8).unwrap(), "M8x1.25 - 6H");
    }

    #[test]
    fn countersink_angle() {
        let d = dims(HoleType::Countersink, HolePurpose::Clearance, "M6");
        let c = CalloutInput { count: 1, dims: &d, depth: CalloutDepth::Blind(10.0), tap_depth: None, symbols: true };
        assert_eq!(hole_callout(&c), "⌀6.6 ↧ 10, ⌵ ⌀12.4 X 90°");
    }
}
