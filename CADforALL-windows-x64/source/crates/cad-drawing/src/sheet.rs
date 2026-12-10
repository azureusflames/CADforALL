//! Drawing sheet: paper size, orientation and margins.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
pub enum SheetSize {
    A4,
    #[default]
    A3,
    A2,
    A1,
    A0,
    AnsiA,
    AnsiB,
    AnsiC,
    AnsiD,
    AnsiE,
    /// Width × height in mm (portrait orientation is ignored for custom sizes).
    Custom { width: f64, height: f64 },
}

impl SheetSize {
    /// (short, long) side in mm.
    pub fn short_long(self) -> (f64, f64) {
        match self {
            SheetSize::A4 => (210.0, 297.0),
            SheetSize::A3 => (297.0, 420.0),
            SheetSize::A2 => (420.0, 594.0),
            SheetSize::A1 => (594.0, 841.0),
            SheetSize::A0 => (841.0, 1189.0),
            SheetSize::AnsiA => (215.9, 279.4),
            SheetSize::AnsiB => (279.4, 431.8),
            SheetSize::AnsiC => (431.8, 558.8),
            SheetSize::AnsiD => (558.8, 863.6),
            SheetSize::AnsiE => (863.6, 1117.6),
            SheetSize::Custom { width, height } => (width.min(height), width.max(height)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Orientation {
    #[default]
    Landscape,
    Portrait,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Margins {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

impl Default for Margins {
    fn default() -> Self {
        Margins { left: 20.0, right: 10.0, top: 10.0, bottom: 10.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Sheet {
    pub size: SheetSize,
    pub orientation: Orientation,
    pub margins: Margins,
}

impl Sheet {
    pub fn new(size: SheetSize, orientation: Orientation) -> Self {
        Sheet { size, orientation, margins: Margins::default() }
    }
    /// (width, height) in mm.
    pub fn dimensions(&self) -> (f64, f64) {
        if let SheetSize::Custom { width, height } = self.size {
            return (width, height);
        }
        let (s, l) = self.size.short_long();
        match self.orientation {
            Orientation::Landscape => (l, s),
            Orientation::Portrait => (s, l),
        }
    }
    /// Drawing frame rectangle (min, max) inside the margins.
    pub fn frame(&self) -> ([f64; 2], [f64; 2]) {
        let (w, h) = self.dimensions();
        let m = self.margins;
        ([m.left, m.bottom], [w - m.right, h - m.top])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a4_landscape() {
        assert_eq!(Sheet::new(SheetSize::A4, Orientation::Landscape).dimensions(), (297.0, 210.0));
        assert_eq!(Sheet::new(SheetSize::AnsiA, Orientation::Portrait).dimensions(), (215.9, 279.4));
    }
}
