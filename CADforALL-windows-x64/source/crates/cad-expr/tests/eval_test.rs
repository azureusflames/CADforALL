mod common;
use cad_expr::*;
use common::*;
use std::collections::HashMap;

fn n(src: &str) -> f64 {
    let v = q(src);
    assert_eq!(v.dim, Dim::UNITLESS, "{src}");
    v.value
}

#[test]
fn precedence_and_associativity() {
    assert_close(n("1 + 2 * 3"), 7.0);
    assert_close(n("(1 + 2) * 3"), 9.0);
    assert_close(n("2 ^ 3 ^ 2"), 512.0);
    assert_close(n("-2 ^ 2"), -4.0);
    assert_close(n("(-2) ^ 2"), 4.0);
    assert_close(n("2 ^ -1"), 0.5);
    assert_close(n("10 - 4 - 3"), 3.0);
    assert_close(n("100 / 10 / 2"), 5.0);
    assert_close(n("7 % 3 * 2"), 2.0);
    assert_close(n("2 ** 3"), 8.0);
    assert_close(n("--3"), 3.0);
    assert_close(n("+3 - -3"), 6.0);
    assert_close(n("1 + 2 < 4"), 1.0);
    assert_close(n("1 < 2 == 1"), 1.0);
}

#[test]
fn numbers() {
    assert_close(n("1e-3"), 0.001);
    assert_close(n(".5"), 0.5);
    assert_close(n("1.5E2"), 150.0);
}

#[test]
fn constants() {
    assert_close(n("pi"), std::f64::consts::PI);
    assert_close(n("PI / 2"), std::f64::consts::FRAC_PI_2);
    assert_close(n("e"), std::f64::consts::E);
    assert_close(n("ln(e)"), 1.0);
}

#[test]
fn functions() {
    assert_close(n("sqrt(16)"), 4.0);
    assert_close(n("abs(-3)"), 3.0);
    assert_close(q("abs(-3mm)").value, 3.0);
    assert_close(n("min(3, 1, 2)"), 1.0);
    assert_close(n("max(3, 1, 2)"), 3.0);
    assert_close(q("max(1in, 20mm)").value, 25.4);
    assert_close(n("floor(2.7) + ceil(2.1) + round(2.5)"), 8.0);
    assert_close(n("pow(2, 10)"), 1024.0);
    assert_close(n("exp(0)"), 1.0);
    assert_close(n("log10(1000)"), 3.0);
    assert_close(n("hypot(3, 4)"), 5.0);
    assert_close(q("hypot(3mm, 4mm)").value, 5.0);
    assert_close(n("clamp(5, 0, 2)"), 2.0);
    assert_close(q("clamp(5mm, 0, 1cm)").value, 5.0);
    assert_close(n("tan(45)"), 1.0);
    assert_close(n("cos(60deg)"), 0.5);
}

#[test]
fn conditionals() {
    assert_close(n("1 < 2 ? 10 : 20"), 10.0);
    assert_close(n("1 > 2 ? 10 : 20"), 20.0);
    assert_close(n("0 ? 1 : 0 ? 2 : 3"), 3.0); // right-assoc
    assert_close(q("if(1in > 20mm, 1mm, 2mm)").value, 1.0);
    assert_close(n("if(1 == 1, 5, 1/0)"), 5.0); // lazy
    assert_close(n("1 >= 1 && 2 <= 2"), 1.0);
    assert_close(n("0 || 1 != 1"), 0.0);
    assert_close(n("!0"), 1.0);
    assert_close(n("0 && 1/0"), 0.0); // short circuit
    assert_close(n("0.1 + 0.2 == 0.3"), 1.0); // tolerant equality
    assert_close(q("25.4mm == 1in ? 1mm : 2mm").value, 1.0);
}

#[test]
fn variables() {
    let mut vars = HashMap::new();
    vars.insert("width".to_string(), Quantity::length_mm(20.0));
    vars.insert("count".to_string(), Quantity::unitless(4.0));
    let ctx = EvalContext::with_vars(MM_DEG, &vars);
    assert_close(evaluate("#width / 2", &ctx, Dim::LENGTH).unwrap(), 10.0);
    assert_close(evaluate("width * count", &ctx, Dim::LENGTH).unwrap(), 80.0);
    assert_close(evaluate("#width + 5", &ctx, Dim::LENGTH).unwrap(), 25.0);
    let e = evaluate("#height + 1", &ctx, Dim::LENGTH).unwrap_err();
    assert_eq!(e.kind, ErrorKind::UnknownVariable("height".into()));
    assert_eq!(e.span, Span::new(0, 7));
    // A closure works as a lookup too.
    let f = |name: &str| (name == "x").then_some(Quantity::angle_rad(1.0));
    let ctx = EvalContext::with_vars(MM_DEG, &f);
    assert_close(evaluate("x * 2", &ctx, Dim::ANGLE).unwrap(), 2.0);
}

#[test]
fn eval_parsed_expr() {
    let e = parse("2 * 3 in").unwrap();
    assert_close(eval_expr(&e, &EvalContext::new(MM_DEG), Dim::LENGTH).unwrap(), 152.4);
}
