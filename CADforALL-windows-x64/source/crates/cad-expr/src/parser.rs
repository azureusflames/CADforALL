//! Pratt parser producing an [`Expr`].

use crate::ast::{BinaryOp, Constant, Expr, ExprKind, UnaryOp, UnitSuffix};
use crate::error::{ErrorKind, ExprError, Span};
use crate::functions::Function;
use crate::lexer::{Tok, Token, tokenize};
use crate::units::lookup_unit;

/// Parse an expression string.
pub fn parse(src: &str) -> Result<Expr, ExprError> {
    let tokens = tokenize(src)?;
    if tokens.len() == 1 {
        return Err(ExprError::new(ErrorKind::Empty, Span::new(0, src.len())));
    }
    let mut p = Parser { tokens, pos: 0 };
    let e = p.expr_bp(0)?;
    match p.peek() {
        Tok::Eof => Ok(e),
        Tok::RParen => Err(p.error_here("an operator (unmatched ')')")),
        _ => Err(p.error_here("an operator")),
    }
}

/// Prefix operators bind tighter than everything but `^`, so `-2^2 == -4`.
const PREFIX_BP: u8 = 15;
const TERNARY_BP: (u8, u8) = (2, 1);

fn infix(tok: &Tok) -> Option<(BinaryOp, u8, u8)> {
    use BinaryOp::*;
    Some(match tok {
        Tok::OrOr => (Or, 3, 4),
        Tok::AndAnd => (And, 5, 6),
        Tok::EqEq => (Eq, 7, 8),
        Tok::Ne => (Ne, 7, 8),
        Tok::Lt => (Lt, 9, 10),
        Tok::Le => (Le, 9, 10),
        Tok::Gt => (Gt, 9, 10),
        Tok::Ge => (Ge, 9, 10),
        Tok::Plus => (Add, 11, 12),
        Tok::Minus => (Sub, 11, 12),
        Tok::Star => (Mul, 13, 14),
        Tok::Slash => (Div, 13, 14),
        Tok::Percent => (Mod, 13, 14),
        Tok::Caret => (Pow, 17, 16), // right-associative
        _ => return None,
    })
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.tokens[self.pos].tok
    }

    fn peek_n(&self, n: usize) -> &Tok {
        let i = (self.pos + n).min(self.tokens.len() - 1);
        &self.tokens[i].tok
    }

    fn span(&self) -> Span {
        self.tokens[self.pos].span
    }

    fn prev_span(&self) -> Span {
        self.tokens[self.pos.saturating_sub(1)].span
    }

    fn bump(&mut self) -> Token {
        let t = self.tokens[self.pos].clone();
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        t
    }

    fn error_here(&self, expected: &str) -> ExprError {
        let kind = match self.peek() {
            Tok::Eof => ErrorKind::UnexpectedEnd(expected.into()),
            t => ErrorKind::UnexpectedToken { found: t.describe(), expected: expected.into() },
        };
        ExprError::new(kind, self.span())
    }

    fn expect(&mut self, tok: Tok, what: &str) -> Result<Span, ExprError> {
        if *self.peek() == tok { Ok(self.bump().span) } else { Err(self.error_here(what)) }
    }

    fn expr_bp(&mut self, min_bp: u8) -> Result<Expr, ExprError> {
        let mut lhs = self.prefix()?;
        loop {
            if *self.peek() == Tok::Question {
                if TERNARY_BP.0 < min_bp {
                    break;
                }
                self.bump();
                let then = self.expr_bp(0)?;
                self.expect(Tok::Colon, "':' of a conditional")?;
                let els = self.expr_bp(TERNARY_BP.1)?;
                let span = lhs.span.to(els.span);
                lhs = Expr::new(ExprKind::Ternary(Box::new(lhs), Box::new(then), Box::new(els)), span);
                continue;
            }
            let Some((op, l_bp, r_bp)) = infix(self.peek()) else { break };
            if l_bp < min_bp {
                break;
            }
            self.bump();
            let rhs = self.expr_bp(r_bp)?;
            let span = lhs.span.to(rhs.span);
            lhs = Expr::new(ExprKind::Binary(op, Box::new(lhs), Box::new(rhs)), span);
        }
        Ok(lhs)
    }

    fn prefix(&mut self) -> Result<Expr, ExprError> {
        let start = self.span();
        match self.peek().clone() {
            Tok::Number(value) => {
                self.bump();
                let unit = self.unit_suffix();
                Ok(Expr::new(ExprKind::Literal { value, unit }, start.to(self.prev_span())))
            }
            Tok::Ident { name, hashed } => {
                self.bump();
                if *self.peek() == Tok::LParen {
                    return self.call(&name, start);
                }
                let kind = match Constant::from_name(&name) {
                    Some(c) if !hashed => ExprKind::Constant(c),
                    _ => return Ok(Expr::new(ExprKind::Variable { name, hashed }, start)),
                };
                // Constants accept a unit suffix too: `pi rad`.
                let e = Expr::new(kind, start);
                Ok(match self.unit_suffix() {
                    Some(u) => Expr::new(ExprKind::WithUnit(Box::new(e), u), start.to(self.prev_span())),
                    None => e,
                })
            }
            Tok::LParen => {
                self.bump();
                let inner = self.expr_bp(0)?;
                self.expect(Tok::RParen, "')'")?;
                let span = start.to(self.prev_span());
                Ok(match self.unit_suffix() {
                    Some(u) => Expr::new(ExprKind::WithUnit(Box::new(inner), u), start.to(self.prev_span())),
                    None => Expr::new(inner.kind, span),
                })
            }
            Tok::Minus | Tok::Plus | Tok::Bang => {
                let op = match self.bump().tok {
                    Tok::Minus => UnaryOp::Neg,
                    Tok::Plus => UnaryOp::Plus,
                    _ => UnaryOp::Not,
                };
                let e = self.expr_bp(PREFIX_BP)?;
                let span = start.to(e.span);
                Ok(Expr::new(ExprKind::Unary(op, Box::new(e)), span))
            }
            _ => Err(self.error_here("a number, variable, function or '('")),
        }
    }

    /// Optional unit after a literal or `)`: `mm`, `in`, `"`, `°`, `mm^2`, `mm^-1`.
    fn unit_suffix(&mut self) -> Option<UnitSuffix> {
        let unit = match self.peek() {
            Tok::Ident { name, hashed: false } if *self.peek_n(1) != Tok::LParen => lookup_unit(name)?,
            Tok::UnitSymbol(s) => lookup_unit(s)?,
            _ => return None,
        };
        self.bump();
        let mut power = 1i8;
        if *self.peek() == Tok::Caret {
            let (neg, num) = match (self.peek_n(1), self.peek_n(2)) {
                (Tok::Minus, Tok::Number(n)) => (true, Some(*n)),
                (Tok::Number(n), _) => (false, Some(*n)),
                _ => (false, None),
            };
            if let Some(n) = num.filter(|n| n.fract() == 0.0 && *n >= 1.0 && *n <= 9.0) {
                for _ in 0..(1 + neg as usize + 1) {
                    self.bump();
                }
                power = if neg { -(n as i8) } else { n as i8 };
            }
        }
        Some(UnitSuffix { unit, power })
    }

    fn call(&mut self, name: &str, start: Span) -> Result<Expr, ExprError> {
        let func = Function::from_name(name)
            .ok_or_else(|| ExprError::new(ErrorKind::UnknownFunction(name.into()), start))?;
        self.bump(); // '('
        let mut args = Vec::new();
        if *self.peek() != Tok::RParen {
            loop {
                args.push(self.expr_bp(0)?);
                match self.peek() {
                    Tok::Comma => {
                        self.bump();
                    }
                    Tok::RParen => break,
                    _ => return Err(self.error_here("',' or ')'")),
                }
            }
        }
        let end = self.expect(Tok::RParen, "')'")?;
        let span = start.to(end);
        func.check_arity(args.len(), span)?;
        Ok(Expr::new(ExprKind::Call(func, args), span))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_with_units() {
        let e = parse("3.5 cm").unwrap();
        match e.kind {
            ExprKind::Literal { value, unit: Some(u) } => {
                assert_eq!(value, 3.5);
                assert_eq!(u.unit.name, "cm");
            }
            k => panic!("{k:?}"),
        }
        assert_eq!(e.span, Span::new(0, 6));
    }

    #[test]
    fn unit_power() {
        let ExprKind::Literal { unit: Some(u), .. } = parse("10mm^2").unwrap().kind else { panic!() };
        assert_eq!(u.power, 2);
        let ExprKind::Literal { unit: Some(u), .. } = parse("10mm^-1").unwrap().kind else { panic!() };
        assert_eq!(u.power, -1);
    }

    #[test]
    fn precedence_shape() {
        let e = parse("1 + 2 * 3").unwrap();
        assert!(matches!(e.kind, ExprKind::Binary(BinaryOp::Add, _, _)));
        let e = parse("-2^2").unwrap();
        assert!(matches!(e.kind, ExprKind::Unary(UnaryOp::Neg, _)));
        let e = parse("2^3^2").unwrap();
        let ExprKind::Binary(BinaryOp::Pow, _, r) = e.kind else { panic!() };
        assert!(matches!(r.kind, ExprKind::Binary(BinaryOp::Pow, _, _)));
    }

    #[test]
    fn variables_and_constants() {
        let e = parse("#pi + pi + w").unwrap();
        assert_eq!(e.variables(), vec!["pi".to_string(), "w".to_string()]);
    }

    #[test]
    fn errors() {
        assert_eq!(parse("").unwrap_err().kind, ErrorKind::Empty);
        assert_eq!(parse("   ").unwrap_err().kind, ErrorKind::Empty);
        assert!(matches!(parse("1 +").unwrap_err().kind, ErrorKind::UnexpectedEnd(_)));
        assert!(matches!(parse("(1 + 2").unwrap_err().kind, ErrorKind::UnexpectedEnd(_)));
        let e = parse("1 + 2)").unwrap_err();
        assert_eq!(e.span, Span::new(5, 6));
        let e = parse("foo(1)").unwrap_err();
        assert_eq!(e.kind, ErrorKind::UnknownFunction("foo".into()));
        assert_eq!(e.span, Span::new(0, 3));
        assert!(matches!(parse("sin(1, 2)").unwrap_err().kind, ErrorKind::ArgCount { .. }));
        assert!(matches!(parse("2 x").unwrap_err().kind, ErrorKind::UnexpectedToken { .. }));
        assert!(parse("1 ? 2").is_err());
    }
}
