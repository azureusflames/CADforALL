mod common;
use cad_expr::*;
use common::*;

#[test]
fn syntax_errors_have_spans() {
    let e = err("1 + * 2");
    assert!(matches!(e.kind, ErrorKind::UnexpectedToken { .. }));
    assert_eq!(e.span, Span::new(4, 5));
    let e = err("(1 + 2");
    assert!(matches!(e.kind, ErrorKind::UnexpectedEnd(_)));
    assert_eq!(e.span, Span::new(6, 6));
    let e = err("2 @ 3");
    assert_eq!(e.kind, ErrorKind::UnexpectedChar('@'));
    assert_eq!(e.span, Span::new(2, 3));
    let e = err("10 mm mm");
    assert_eq!(e.span, Span::new(6, 8));
    assert_eq!(err("").kind, ErrorKind::Empty);
    assert!(matches!(err("min()").kind, ErrorKind::ArgCount { .. }));
    assert!(matches!(err("clamp(1, 2)").kind, ErrorKind::ArgCount { .. }));
    assert!(matches!(err("max(1 2)").kind, ErrorKind::UnexpectedToken { .. }));
}

#[test]
fn friendly_messages() {
    assert_eq!(err("bogus(1)").message(), "unknown function 'bogus'");
    assert_eq!(err("1 +").message(), "the expression ended early; expected a number, variable, function or '('");
    assert_eq!(err("1 + 2)").message(), "unexpected ')'; expected an operator (unmatched ')')");
    let e = err("1 + #nope");
    assert_eq!(e.render("1 + #nope"), "unknown variable 'nope'\n  1 + #nope\n      ^^^^^");
}

#[test]
fn math_errors() {
    let e = err("1 / (2 - 2)");
    assert_eq!(e.kind, ErrorKind::DivisionByZero);
    assert_eq!(e.span, Span::new(4, 11));
    assert_eq!(err("5mm % 0mm").kind, ErrorKind::DivisionByZero);
    assert!(matches!(err("sqrt(-1)").kind, ErrorKind::Domain(_)));
    assert!(matches!(err("ln(0)").kind, ErrorKind::Domain(_)));
    assert!(matches!(err("clamp(1, 3, 2)").kind, ErrorKind::Domain(_)));
    assert_eq!(err("10^400").kind, ErrorKind::NotFinite);
    assert!(matches!(err("(1mm + 1)mm").kind, ErrorKind::Domain(_)));
}

#[test]
fn display_includes_column() {
    assert_eq!(err("2 @").to_string(), "unexpected character '@' (at column 3)");
}
