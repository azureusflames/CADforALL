//! Inch parts (values in inches in the tables, converted to mm on use).
//!
//! Sources:
//! * ASME B18.3 socket head cap screws (1960 series): head Ø A max, head
//!   height H max = D, hex key J, key engagement T min; thread length
//!   LT = 2D + 0.50 in.
//! * ASME B18.2.2 finished hex nuts (1/4"–3/4") and B18.6.3 machine screw
//!   hex nuts (#4–#10): width across flats F, thickness H.
//! * ASME B18.22.1 plain washers, SAE (narrow) series: ID, OD, thickness.
//! * ASME B18.3 button head socket cap screws: head Ø A max, height H max,
//!   hex key J, key engagement T min (#2 is a manufacturer size, B18.3
//!   lists #0–5/8; values from supplier tables).
//! * ASME B18.3 flat countersunk socket head cap screws (82°): head Ø A
//!   (theoretical sharp, = the Hole feature's countersink Ø), H =
//!   (A − D) / 2 / tan 41°, key J, T min.
//! * Nylon insert lock nuts (ASME B18.16.6 / IFI-100/107, values as listed by
//!   fastener suppliers, vendor-typical): F, hex height (= B18.2.2 /
//!   B18.6.3 nut), total height.

pub const IN: f64 = 25.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UncScrewRow {
    pub size: &'static str,
    pub d: f64,
    pub tpi: f64,
    pub head: f64,
    pub key: f64,
    pub t: f64,
    /// Length range (in).
    pub l: (f64, f64),
}

const fn s(size: &'static str, d: f64, tpi: f64, head: f64, key: f64, t: f64, l: (f64, f64)) -> UncScrewRow {
    UncScrewRow { size, d, tpi, head, key, t, l }
}

pub const UNC_SHCS: [UncScrewRow; 9] = [
    s("#2-56", 0.086, 56.0, 0.140, 5.0 / 64.0, 0.037, (0.125, 0.5)),
    s("#4-40", 0.112, 40.0, 0.183, 3.0 / 32.0, 0.051, (0.25, 1.0)),
    s("#6-32", 0.138, 32.0, 0.226, 7.0 / 64.0, 0.064, (0.25, 1.25)),
    s("#8-32", 0.164, 32.0, 0.270, 9.0 / 64.0, 0.077, (0.25, 1.5)),
    s("#10-24", 0.190, 24.0, 0.312, 5.0 / 32.0, 0.090, (0.375, 2.0)),
    s("1/4-20", 0.25, 20.0, 0.375, 3.0 / 16.0, 0.120, (0.375, 2.5)),
    s("5/16-18", 0.3125, 18.0, 0.469, 0.25, 0.151, (0.5, 3.0)),
    s("3/8-16", 0.375, 16.0, 0.562, 5.0 / 16.0, 0.182, (0.5, 3.0)),
    s("1/2-13", 0.5, 13.0, 0.750, 3.0 / 8.0, 0.245, (0.75, 3.0)),
];

/// Standard inch lengths (in).
pub const INCH_LENGTHS: [f64; 17] = [0.125, 0.1875, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875, 1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 2.5, 2.75, 3.0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UncNutRow {
    pub size: &'static str,
    pub d: f64,
    pub tpi: f64,
    /// Across flats.
    pub f: f64,
    /// Thickness.
    pub h: f64,
}

const fn n(size: &'static str, d: f64, tpi: f64, f: f64, h: f64) -> UncNutRow {
    UncNutRow { size, d, tpi, f, h }
}

pub const UNC_NUTS: [UncNutRow; 12] = [
    n("#2-56", 0.086, 56.0, 3.0 / 16.0, 1.0 / 16.0),
    n("#4-40", 0.112, 40.0, 0.25, 3.0 / 32.0),
    n("#6-32", 0.138, 32.0, 5.0 / 16.0, 7.0 / 64.0),
    n("#8-32", 0.164, 32.0, 11.0 / 32.0, 0.125),
    n("#10-24", 0.190, 24.0, 0.375, 0.125),
    n("1/4-20", 0.25, 20.0, 7.0 / 16.0, 7.0 / 32.0),
    n("5/16-18", 0.3125, 18.0, 0.5, 17.0 / 64.0),
    n("3/8-16", 0.375, 16.0, 9.0 / 16.0, 21.0 / 64.0),
    n("7/16-14", 0.4375, 14.0, 11.0 / 16.0, 0.375),
    n("1/2-13", 0.5, 13.0, 0.75, 7.0 / 16.0),
    n("5/8-11", 0.625, 11.0, 15.0 / 16.0, 35.0 / 64.0),
    n("3/4-10", 0.75, 10.0, 1.125, 41.0 / 64.0),
];

/// Button / flat head socket screw (inches).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UncHeadRow {
    pub size: &'static str,
    pub d: f64,
    pub tpi: f64,
    pub head: f64,
    pub k: f64,
    pub key: f64,
    pub t: f64,
    pub l: (f64, f64),
}

#[allow(clippy::too_many_arguments)]
const fn hd(size: &'static str, d: f64, tpi: f64, head: f64, k: f64, key: f64, t: f64, l: (f64, f64)) -> UncHeadRow {
    UncHeadRow { size, d, tpi, head, k, key, t, l }
}

/// ASME B18.3 button head socket cap screws.
pub const UNC_BUTTON: [UncHeadRow; 9] = [
    hd("#2-56", 0.086, 56.0, 0.164, 0.045, 0.050, 0.028, (0.125, 0.5)),
    hd("#4-40", 0.112, 40.0, 0.213, 0.059, 1.0 / 16.0, 0.035, (0.125, 1.0)),
    hd("#6-32", 0.138, 32.0, 0.262, 0.073, 5.0 / 64.0, 0.044, (0.25, 1.0)),
    hd("#8-32", 0.164, 32.0, 0.312, 0.087, 3.0 / 32.0, 0.052, (0.25, 1.0)),
    hd("#10-24", 0.190, 24.0, 0.361, 0.101, 0.125, 0.070, (0.25, 1.0)),
    hd("1/4-20", 0.25, 20.0, 0.437, 0.132, 5.0 / 32.0, 0.087, (0.375, 1.0)),
    hd("5/16-18", 0.3125, 18.0, 0.547, 0.166, 3.0 / 16.0, 0.105, (0.5, 1.0)),
    hd("3/8-16", 0.375, 16.0, 0.656, 0.199, 7.0 / 32.0, 0.122, (0.5, 1.25)),
    hd("1/2-13", 0.5, 13.0, 0.875, 0.265, 5.0 / 16.0, 0.175, (0.75, 1.5)),
];

const fn fh(size: &'static str, d: f64, tpi: f64, head: f64, key: f64, t: f64, l: (f64, f64)) -> UncHeadRow {
    // H = (A − D) / 2 / tan(41°)
    UncHeadRow { size, d, tpi, head, k: (head - d) / 2.0 / 0.869_286_737_8, key, t, l }
}

/// ASME B18.3 flat countersunk socket head cap screws (82°, length overall).
pub const UNC_FLAT: [UncHeadRow; 8] = [
    fh("#4-40", 0.112, 40.0, 0.255, 1.0 / 16.0, 0.025, (0.25, 1.0)),
    fh("#6-32", 0.138, 32.0, 0.307, 5.0 / 64.0, 0.031, (0.25, 1.25)),
    fh("#8-32", 0.164, 32.0, 0.359, 3.0 / 32.0, 0.038, (0.25, 1.5)),
    fh("#10-24", 0.190, 24.0, 0.411, 0.125, 0.044, (0.375, 2.0)),
    fh("1/4-20", 0.25, 20.0, 0.531, 5.0 / 32.0, 0.059, (0.5, 2.5)),
    fh("5/16-18", 0.3125, 18.0, 0.656, 3.0 / 16.0, 0.074, (0.5, 3.0)),
    fh("3/8-16", 0.375, 16.0, 0.781, 7.0 / 32.0, 0.088, (0.75, 3.0)),
    fh("1/2-13", 0.5, 13.0, 0.938, 5.0 / 16.0, 0.117, (1.0, 3.0)),
];

/// Nylon insert lock nut: F, hex height m, total height h (inches).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UncLockRow {
    pub size: &'static str,
    pub d: f64,
    pub tpi: f64,
    pub f: f64,
    pub m: f64,
    pub h: f64,
}

const fn ln(size: &'static str, d: f64, tpi: f64, f: f64, m: f64, h: f64) -> UncLockRow {
    UncLockRow { size, d, tpi, f, m, h }
}

pub const UNC_LOCKNUTS: [UncLockRow; 9] = [
    ln("#4-40", 0.112, 40.0, 0.25, 3.0 / 32.0, 0.141),
    ln("#6-32", 0.138, 32.0, 5.0 / 16.0, 7.0 / 64.0, 0.172),
    ln("#8-32", 0.164, 32.0, 11.0 / 32.0, 0.125, 0.203),
    ln("#10-24", 0.190, 24.0, 0.375, 0.125, 0.236),
    ln("1/4-20", 0.25, 20.0, 7.0 / 16.0, 7.0 / 32.0, 0.281),
    ln("5/16-18", 0.3125, 18.0, 0.5, 17.0 / 64.0, 0.328),
    ln("3/8-16", 0.375, 16.0, 9.0 / 16.0, 21.0 / 64.0, 0.375),
    ln("7/16-14", 0.4375, 14.0, 11.0 / 16.0, 0.375, 0.453),
    ln("1/2-13", 0.5, 13.0, 0.75, 7.0 / 16.0, 0.469),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SaeWasherRow {
    pub size: &'static str,
    pub id: f64,
    pub od: f64,
    pub t: f64,
}

const fn w(size: &'static str, id: f64, od: f64, t: f64) -> SaeWasherRow {
    SaeWasherRow { size, id, od, t }
}

/// Keyed by the screw size so "1/4-20" works for screw, nut and washer.
pub const SAE_WASHERS: [SaeWasherRow; 8] = [
    w("#6-32", 0.156, 0.375, 0.049),
    w("#8-32", 0.188, 0.438, 0.049),
    w("#10-24", 0.219, 0.500, 0.049),
    w("1/4-20", 0.281, 0.625, 0.065),
    w("5/16-18", 0.344, 0.688, 0.065),
    w("3/8-16", 0.406, 0.812, 0.065),
    w("7/16-14", 0.469, 0.922, 0.065),
    w("1/2-13", 0.531, 1.062, 0.095),
];

/// "3/4", "1-1/4", "2" — fraction label of an inch value (to 1/64").
pub fn fraction(inches: f64) -> String {
    let n64 = (inches * 64.0).round() as i64;
    let whole = n64 / 64;
    let mut num = n64 % 64;
    let mut den = 64;
    while num > 0 && num % 2 == 0 {
        num /= 2;
        den /= 2;
    }
    match (whole, num) {
        (w, 0) => format!("{w}"),
        (0, n) => format!("{n}/{den}"),
        (w, n) => format!("{w}-{n}/{den}"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn fractions() {
        assert_eq!(super::fraction(0.75), "3/4");
        assert_eq!(super::fraction(1.25), "1-1/4");
        assert_eq!(super::fraction(2.0), "2");
        assert_eq!(super::fraction(0.375), "3/8");
    }
}
