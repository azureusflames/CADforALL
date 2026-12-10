//! Low-level Part 21 entity emitter.

use cad_core::DVec3;
use std::fmt::Write;

pub struct Emitter {
    pub out: String,
    next: u64,
}

/// Part 21 REAL literal (always contains a decimal point).
pub fn real(v: f64) -> String {
    if !v.is_finite() || v.abs() < 1e-14 {
        return "0.".into();
    }
    let s = format!("{}", (v * 1e12).round() / 1e12);
    if s.contains('.') { s } else { s + "." }
}

/// Part 21 string literal.
pub fn string(s: &str) -> String {
    let mut o = String::from("'");
    for c in s.chars() {
        match c {
            '\'' => o.push_str("''"),
            '\\' => o.push_str("\\\\"),
            c if c.is_ascii() && !c.is_ascii_control() => o.push(c),
            c if c.is_ascii_control() => {}
            c => {
                let _ = write!(o, "\\X2\\{:04X}\\X0\\", c as u32 & 0xFFFF);
            }
        }
    }
    o.push('\'');
    o
}

pub fn refs(ids: &[u64]) -> String {
    format!("({})", ids.iter().map(|i| format!("#{i}")).collect::<Vec<_>>().join(","))
}

impl Emitter {
    pub fn new() -> Self {
        Emitter { out: String::new(), next: 1 }
    }
    /// Emit `#n=<body>;` and return n.
    pub fn add(&mut self, body: impl AsRef<str>) -> u64 {
        let id = self.next;
        self.next += 1;
        let _ = writeln!(self.out, "#{id}={};", body.as_ref());
        id
    }
    pub fn point(&mut self, p: DVec3) -> u64 {
        self.add(format!("CARTESIAN_POINT('',({},{},{}))", real(p.x), real(p.y), real(p.z)))
    }
    pub fn direction(&mut self, d: DVec3) -> u64 {
        self.add(format!("DIRECTION('',({},{},{}))", real(d.x), real(d.y), real(d.z)))
    }
    pub fn axis2(&mut self, origin: DVec3, z: DVec3, x: DVec3) -> u64 {
        let (o, zd, xd) = (self.point(origin), self.direction(z), self.direction(x));
        self.add(format!("AXIS2_PLACEMENT_3D('',#{o},#{zd},#{xd})"))
    }
}

/// Days-from-civil inverse: (year, month, day, h, m, s) for a UNIX timestamp.
pub fn timestamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}", rem / 3600, rem / 60 % 60, rem % 60)
}
