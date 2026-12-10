mod common;
use cad_expr::*;
use common::*;

#[test]
fn length_suffixes_attached_and_spaced() {
    for (src, mm) in [
        ("10mm", 10.0),
        ("10 mm", 10.0),
        ("2 in", 50.8),
        ("2in", 50.8),
        ("3.5 cm", 35.0),
        ("1ft", 304.8),
        ("1\"", 25.4),
        ("1'", 304.8),
        ("1.5 m", 1500.0),
        ("1e-3 m", 1.0),
        (".5in", 12.7),
        ("2 inches", 50.8),
        ("1 yd", 914.4),
        ("500um", 0.5),
    ] {
        let v = q(src);
        assert_eq!(v.dim, Dim::LENGTH, "{src}");
        assert_close(v.value, mm);
    }
}

#[test]
fn angle_suffixes() {
    assert_close(q("45deg").value, std::f64::consts::FRAC_PI_4);
    assert_close(q("30°").value, std::f64::consts::PI / 6.0);
    assert_close(q("0.5 rad").value, 0.5);
    assert_close(q("90 degrees").value, std::f64::consts::FRAC_PI_2);
    assert_eq!(q("1 rad").dim, Dim::ANGLE);
}

#[test]
fn unit_powers_and_paren_units() {
    let a = q("10mm^2");
    assert_eq!(a.dim, Dim::AREA);
    assert_close(a.value, 10.0);
    let a = q("(10mm)^2");
    assert_eq!(a.dim, Dim::AREA);
    assert_close(a.value, 100.0);
    assert_close(q("1 in^2").value, 645.16);
    assert_eq!(q("2 cm^3").dim, Dim::VOLUME);
    assert_close(q("2 cm^3").value, 2000.0);
    assert_close(q("(1 + 2) in").value, 76.2);
}

#[test]
fn dimensional_analysis() {
    assert_eq!(q("10mm * 2").dim, Dim::LENGTH);
    assert_eq!(q("10mm / 2mm").dim, Dim::UNITLESS);
    assert_close(q("10mm / 2mm").value, 5.0);
    assert_eq!(q("10mm * 2mm").dim, Dim::AREA);
    assert_eq!(q("sin(30deg)").dim, Dim::UNITLESS);
    assert_close(q("sin(30deg)").value, 0.5);
    assert_eq!(q("1 / 2mm").dim, Dim::new(-1, 0));
    assert_eq!(q("sqrt(16mm^2)").dim, Dim::LENGTH);
    assert_close(q("sqrt(16mm^2)").value, 4.0);
    assert_eq!(q("10mm * 1deg").dim, Dim::new(1, 1));
    assert_close(q("1in + 1mm").value, 26.4);
    assert_close(q("1ft - 6in").value, 152.4);
}

#[test]
fn add_length_to_angle_is_error() {
    let e = err("10mm + 5deg");
    assert_eq!(e.message(), "cannot add length and angle");
    assert_eq!(e.span, Span::new(0, 11));
    assert!(matches!(err("10mm + 10mm^2").kind, ErrorKind::IncompatibleDims { .. }));
    assert!(matches!(err("1mm < 1deg").kind, ErrorKind::IncompatibleDims { .. }));
    // Unitless non-literal values are not silently given units.
    assert!(matches!(err("10mm + 4mm/2mm").kind, ErrorKind::IncompatibleDims { .. }));
}

#[test]
fn bare_numbers_take_default_units() {
    let ctx = EvalContext::new(IN_RAD);
    assert_close(evaluate("2", &ctx, Dim::LENGTH).unwrap(), 50.8);
    assert_close(evaluate("1in + 1", &ctx, Dim::LENGTH).unwrap(), 50.8);
    assert_close(evaluate("10mm + 1", &ctx, Dim::LENGTH).unwrap(), 35.4);
    assert_close(evaluate("2", &ctx, Dim::AREA).unwrap(), 2.0 * 645.16);
    assert_close(evaluate("1.5", &ctx, Dim::ANGLE).unwrap(), 1.5);
    assert_close(ev("90", Dim::ANGLE), std::f64::consts::FRAC_PI_2);
    assert_close(ev("2 * 3 + 1", Dim::LENGTH), 7.0);
    assert_close(ev("10mm + 5", Dim::LENGTH), 15.0);
    assert_close(ev("max(5, 1cm)", Dim::LENGTH), 10.0);
    assert_close(ev("10", Dim::UNITLESS), 10.0);
}

#[test]
fn wrong_expected_dim() {
    let ctx = EvalContext::new(MM_DEG);
    let e = evaluate("10mm", &ctx, Dim::ANGLE).unwrap_err();
    assert_eq!(e.message(), "expected angle, but the expression is length");
    assert!(evaluate("10mm/2mm", &ctx, Dim::LENGTH).is_err());
    assert!(evaluate("10mm*2mm", &ctx, Dim::LENGTH).is_err());
    assert!(evaluate("3 in", &ctx, Dim::UNITLESS).is_err());
}

#[test]
fn trig_with_default_angle_unit() {
    assert_close(q("sin(30)").value, 0.5); // degrees default
    let ctx = EvalContext::new(IN_RAD);
    assert_close(evaluate_quantity("cos(pi)", &ctx).unwrap().value, -1.0);
    assert_close(evaluate_quantity("sin(90deg)", &ctx).unwrap().value, 1.0);
    let e = err("sin(10mm)");
    assert_eq!(e.message(), "sin() expects an angle, but got length");
}

#[test]
fn inverse_trig_returns_angles() {
    let a = q("asin(0.5)");
    assert_eq!(a.dim, Dim::ANGLE);
    assert_close(a.value, std::f64::consts::PI / 6.0);
    assert_close(ev("acos(0)", Dim::ANGLE), std::f64::consts::FRAC_PI_2);
    assert_close(ev("atan(1)", Dim::ANGLE), std::f64::consts::FRAC_PI_4);
    assert_close(ev("atan2(1mm, 1mm)", Dim::ANGLE), std::f64::consts::FRAC_PI_4);
    assert_close(ev("atan2(1in, 25.4mm)", Dim::ANGLE), std::f64::consts::FRAC_PI_4);
    assert!(matches!(err("asin(2)").kind, ErrorKind::Domain(_)));
    assert!(matches!(err("asin(1mm)").kind, ErrorKind::BadArgument { .. }));
    assert!(matches!(err("atan2(1mm, 1deg)").kind, ErrorKind::IncompatibleDims { .. }));
}

#[test]
fn rounding_uses_display_units() {
    let ctx = EvalContext::new(IN_RAD);
    assert_close(evaluate("floor(1.7in)", &ctx, Dim::LENGTH).unwrap(), 25.4);
    assert_close(ev("round(12.6mm)", Dim::LENGTH), 13.0);
    assert_close(ev("ceil(12.1)", Dim::UNITLESS), 13.0);
}

#[test]
fn power_dimensions() {
    assert_eq!(q("(2mm)^3").dim, Dim::VOLUME);
    assert_eq!(q("pow(4mm^2, 0.5)").dim, Dim::LENGTH);
    assert!(matches!(err("(2mm)^0.5").kind, ErrorKind::Domain(_)));
    assert!(matches!(err("2^(1mm)").kind, ErrorKind::BadArgument { .. }));
    assert!(matches!(err("sqrt(2mm)").kind, ErrorKind::BadArgument { .. }));
    assert!(matches!(err("exp(1mm)").kind, ErrorKind::BadArgument { .. }));
}
