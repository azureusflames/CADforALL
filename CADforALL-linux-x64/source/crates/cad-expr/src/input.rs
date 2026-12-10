//! Helpers for UI input fields (which accept full expressions).

use crate::context::EvalContext;
use crate::dimension::Dim;
use crate::error::ExprError;
use crate::eval::evaluate;
use crate::format::format_value;

/// Evaluate field text for the `expected` dimension (internal units).
pub fn parse_input(text: &str, ctx: &EvalContext, expected: Dim) -> Result<f64, ExprError> {
    evaluate(text, ctx, expected)
}

/// Parse a length field ("10", "2 in", "#w/2") into mm.
pub fn parse_length(text: &str, ctx: &EvalContext) -> Result<f64, ExprError> {
    evaluate(text, ctx, Dim::LENGTH)
}

/// Parse an angle field ("45", "0.5 rad", "30°") into radians.
pub fn parse_angle(text: &str, ctx: &EvalContext) -> Result<f64, ExprError> {
    evaluate(text, ctx, Dim::ANGLE)
}

/// Parse a unitless field ("3", "#count * 2").
pub fn parse_number(text: &str, ctx: &EvalContext) -> Result<f64, ExprError> {
    evaluate(text, ctx, Dim::UNITLESS)
}

/// Evaluate field text and format the result back in document units,
/// e.g. `"1in + 2"` -> `"3 in"` with inch defaults.
pub fn reformat_input(text: &str, ctx: &EvalContext, expected: Dim, precision: usize) -> Result<String, ExprError> {
    let v = evaluate(text, ctx, expected)?;
    Ok(format_value(v, expected, ctx.units, precision))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DocUnits;
    use cad_core::{AngleUnit, LengthUnit};

    #[test]
    fn fields() {
        let ctx = EvalContext::new(DocUnits::new(LengthUnit::Inch, AngleUnit::Degree));
        assert_eq!(parse_length("2", &ctx).unwrap(), 50.8);
        assert_eq!(parse_length("10mm", &ctx).unwrap(), 10.0);
        assert!((parse_angle("90", &ctx).unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        assert_eq!(parse_number("2*3", &ctx).unwrap(), 6.0);
        assert!(parse_number("2mm", &ctx).is_err());
        assert_eq!(reformat_input("1in + 2", &ctx, Dim::LENGTH, 3).unwrap(), "3 in");
    }
}
