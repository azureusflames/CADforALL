//! Inch parts (values in inches in the tables, converted to mm on use).
//!
//! Sources:
//! * ASME B18.3 socket head cap screws (1960 series): head Ø A max, head
//!   height H max = D, hex key J, key engagement T min; thread length
//!   LT = 2D + 0.50 in.
//! * ASME B18.2.2 finished hex nuts (1/4"–3/4") and B18.6.3 machine screw
//!   hex nuts (#4–#10): width across flats F, thickness H.
//! * ASME B18.22.1 plain washers, SAE (narrow) series: ID, OD, thickness.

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

pub const UNC_SHCS: [UncScrewRow; 8] = [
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
pub const INCH_LENGTHS: [f64; 15] = [0.25, 0.375, 0.5, 0.625, 0.75, 0.875, 1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 2.5, 2.75, 3.0];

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

pub const UNC_NUTS: [UncNutRow; 11] = [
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
