//! Parallel keys after DIN 6885-1 / ISO 773: key size from the shaft diameter.

use serde::{Deserialize, Serialize};

/// Key width b, height h, shaft keyway depth t1 and hub keyway depth t2 (mm).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeySize {
    pub width: f64,
    pub height: f64,
    pub shaft_depth: f64,
    pub hub_depth: f64,
}

/// (diameter over, up to, b, h, t1, t2)
const TABLE: [(f64, f64, f64, f64, f64, f64); 20] = [
    (6.0, 8.0, 2.0, 2.0, 1.2, 1.0),
    (8.0, 10.0, 3.0, 3.0, 1.8, 1.4),
    (10.0, 12.0, 4.0, 4.0, 2.5, 1.8),
    (12.0, 17.0, 5.0, 5.0, 3.0, 2.3),
    (17.0, 22.0, 6.0, 6.0, 3.5, 2.8),
    (22.0, 30.0, 8.0, 7.0, 4.0, 3.3),
    (30.0, 38.0, 10.0, 8.0, 5.0, 3.3),
    (38.0, 44.0, 12.0, 8.0, 5.0, 3.3),
    (44.0, 50.0, 14.0, 9.0, 5.5, 3.8),
    (50.0, 58.0, 16.0, 10.0, 6.0, 4.3),
    (58.0, 65.0, 18.0, 11.0, 7.0, 4.4),
    (65.0, 75.0, 20.0, 12.0, 7.5, 4.9),
    (75.0, 85.0, 22.0, 14.0, 9.0, 5.4),
    (85.0, 95.0, 25.0, 14.0, 9.0, 5.4),
    (95.0, 110.0, 28.0, 16.0, 10.0, 6.4),
    (110.0, 130.0, 32.0, 18.0, 11.0, 7.4),
    (130.0, 150.0, 36.0, 20.0, 12.0, 8.4),
    (150.0, 170.0, 40.0, 22.0, 13.0, 9.4),
    (170.0, 200.0, 45.0, 25.0, 15.0, 10.4),
    (200.0, 230.0, 50.0, 28.0, 17.0, 11.4),
];

/// Key for a shaft of diameter `d` (None below 6 mm or above 230 mm).
/// The ranges are "over … up to": d = 8 → 2 × 2.
pub fn din6885(d: f64) -> Option<KeySize> {
    TABLE
        .iter()
        .find(|r| d > r.0 && d <= r.1)
        .map(|r| KeySize { width: r.2, height: r.3, shaft_depth: r.4, hub_depth: r.5 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_lookup() {
        assert_eq!(din6885(8.0).unwrap().width, 2.0);
        assert_eq!(din6885(8.5).unwrap().width, 3.0);
        let k = din6885(25.0).unwrap();
        assert_eq!((k.width, k.height, k.hub_depth), (8.0, 7.0, 3.3));
        assert!(din6885(5.0).is_none());
    }
}
