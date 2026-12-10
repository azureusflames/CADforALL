#![allow(dead_code)]
use cad_core::{AngleUnit, LengthUnit};
use cad_expr::*;

pub const MM_DEG: DocUnits = DocUnits::new(LengthUnit::Millimeter, AngleUnit::Degree);
pub const IN_RAD: DocUnits = DocUnits::new(LengthUnit::Inch, AngleUnit::Radian);

pub fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

#[track_caller]
pub fn assert_close(a: f64, b: f64) {
    assert!(close(a, b), "{a} != {b}");
}

/// Evaluate with mm/deg defaults and inferred dimension.
pub fn q(src: &str) -> Quantity {
    evaluate_quantity(src, &EvalContext::new(MM_DEG)).unwrap_or_else(|e| panic!("{}", e.render(src)))
}

pub fn ev(src: &str, expected: Dim) -> f64 {
    evaluate(src, &EvalContext::new(MM_DEG), expected).unwrap_or_else(|e| panic!("{}", e.render(src)))
}

pub fn err(src: &str) -> ExprError {
    evaluate_quantity(src, &EvalContext::new(MM_DEG)).expect_err(src)
}
