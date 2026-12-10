mod common;
use cad_expr::*;
use common::*;

#[test]
fn format_then_parse_roundtrip() {
    for units in [MM_DEG, IN_RAD] {
        let ctx = EvalContext::new(units);
        for (v, dim) in [(12.5, Dim::LENGTH), (645.16, Dim::AREA), (0.7, Dim::ANGLE), (3.0, Dim::UNITLESS)] {
            let s = format_value(v, dim, units, 12);
            let back = evaluate(&s, &ctx, dim).unwrap_or_else(|e| panic!("{s}: {e}"));
            assert!(close(back, v), "{s}: {back} != {v}");
        }
    }
}

#[test]
fn format_examples() {
    assert_eq!(format_value(12.5, Dim::LENGTH, MM_DEG, 3), "12.5 mm");
    assert_eq!(format_value(12.5, Dim::LENGTH, IN_RAD, 3), "0.492 in");
    assert_eq!(format_quantity(Quantity::angle_rad(std::f64::consts::PI), MM_DEG, 2), "180 deg");
    assert_eq!(unit_label(Dim::VOLUME, MM_DEG), "mm^3");
    assert_eq!(unit_label(Dim::UNITLESS, MM_DEG), "");
}

#[test]
fn input_helpers() {
    let ctx = EvalContext::new(MM_DEG);
    assert_close(parse_length("1in + 1", &ctx).unwrap(), 26.4);
    assert_close(parse_angle("pi rad / 2", &ctx).unwrap(), std::f64::consts::FRAC_PI_2);
    assert_close(parse_input("2 cm^2", &ctx, Dim::AREA).unwrap(), 200.0);
    assert_eq!(reformat_input("1 in", &ctx, Dim::LENGTH, 2).unwrap(), "25.4 mm");
    assert!(parse_length("45deg", &ctx).is_err());
}
