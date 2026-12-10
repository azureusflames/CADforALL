//! Tokenizer for the expression language.

use crate::error::{ErrorKind, ExprError, Span};

/// Token kinds.
#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Number(f64),
    /// Identifier; `hashed` when written with a leading `#` (Onshape style).
    Ident { name: String, hashed: bool },
    /// Symbolic unit: `"`, `'` or `°`.
    UnitSymbol(&'static str),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    Percent,
    LParen,
    RParen,
    Comma,
    Question,
    Colon,
    Lt,
    Le,
    Gt,
    Ge,
    EqEq,
    Ne,
    AndAnd,
    OrOr,
    Bang,
    Eof,
}

impl Tok {
    /// Short description for error messages.
    pub fn describe(&self) -> String {
        match self {
            Tok::Number(n) => format!("number {n}"),
            Tok::Ident { name, hashed: true } => format!("'#{name}'"),
            Tok::Ident { name, .. } => format!("'{name}'"),
            Tok::UnitSymbol(s) => format!("unit '{s}'"),
            Tok::Eof => "end of expression".into(),
            other => format!("'{}'", other.symbol()),
        }
    }

    fn symbol(&self) -> &'static str {
        match self {
            Tok::Plus => "+",
            Tok::Minus => "-",
            Tok::Star => "*",
            Tok::Slash => "/",
            Tok::Caret => "^",
            Tok::Percent => "%",
            Tok::LParen => "(",
            Tok::RParen => ")",
            Tok::Comma => ",",
            Tok::Question => "?",
            Tok::Colon => ":",
            Tok::Lt => "<",
            Tok::Le => "<=",
            Tok::Gt => ">",
            Tok::Ge => ">=",
            Tok::EqEq => "==",
            Tok::Ne => "!=",
            Tok::AndAnd => "&&",
            Tok::OrOr => "||",
            Tok::Bang => "!",
            _ => "?",
        }
    }
}

/// A token with its source span.
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
}

/// Tokenize `src`. The result always ends with an [`Tok::Eof`] token.
pub fn tokenize(src: &str) -> Result<Vec<Token>, ExprError> {
    let mut lx = Lexer { src, pos: 0, out: Vec::new() };
    lx.run()?;
    Ok(lx.out)
}

struct Lexer<'a> {
    src: &'a str,
    pos: usize,
    out: Vec<Token>,
}

impl Lexer<'_> {
    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn peek_at(&self, n: usize) -> Option<char> {
        self.src[self.pos..].chars().nth(n)
    }

    fn push(&mut self, tok: Tok, start: usize) {
        self.out.push(Token { tok, span: Span::new(start, self.pos) });
    }

    fn run(&mut self) -> Result<(), ExprError> {
        while let Some(c) = self.peek() {
            let start = self.pos;
            if c.is_whitespace() {
                self.pos += c.len_utf8();
            } else if c.is_ascii_digit() || (c == '.' && self.peek_at(1).is_some_and(|d| d.is_ascii_digit())) {
                self.number()?;
            } else if c == '#' || c == '_' || c.is_alphabetic() {
                self.ident()?;
            } else {
                self.pos += c.len_utf8();
                let tok = self.operator(c, start)?;
                self.push(tok, start);
            }
        }
        let end = self.src.len();
        self.out.push(Token { tok: Tok::Eof, span: Span::new(end, end) });
        Ok(())
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.pos += c.len_utf8();
            true
        } else {
            false
        }
    }

    fn operator(&mut self, c: char, start: usize) -> Result<Tok, ExprError> {
        Ok(match c {
            '+' => Tok::Plus,
            '-' | '−' => Tok::Minus,
            '*' if self.eat('*') => Tok::Caret,
            '*' | '×' | '·' => Tok::Star,
            '/' | '÷' => Tok::Slash,
            '^' => Tok::Caret,
            '%' => Tok::Percent,
            '(' => Tok::LParen,
            ')' => Tok::RParen,
            ',' => Tok::Comma,
            '?' => Tok::Question,
            ':' => Tok::Colon,
            '<' if self.eat('=') => Tok::Le,
            '<' => Tok::Lt,
            '>' if self.eat('=') => Tok::Ge,
            '>' => Tok::Gt,
            '=' if self.eat('=') => Tok::EqEq,
            '!' if self.eat('=') => Tok::Ne,
            '!' => Tok::Bang,
            '&' if self.eat('&') => Tok::AndAnd,
            '|' if self.eat('|') => Tok::OrOr,
            '"' | '”' | '″' => Tok::UnitSymbol("\""),
            '\'' | '’' | '′' => Tok::UnitSymbol("'"),
            '°' => Tok::UnitSymbol("°"),
            _ => return Err(ExprError::new(ErrorKind::UnexpectedChar(c), Span::new(start, self.pos))),
        })
    }

    fn digits(&mut self) {
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
    }

    fn number(&mut self) -> Result<(), ExprError> {
        let start = self.pos;
        self.digits();
        if self.peek() == Some('.') {
            self.pos += 1;
            self.digits();
        }
        // Exponent only when followed by digits (so `2em` is not an exponent).
        if matches!(self.peek(), Some('e' | 'E')) {
            let sign = matches!(self.peek_at(1), Some('+' | '-')) as usize;
            if self.peek_at(1 + sign).is_some_and(|c| c.is_ascii_digit()) {
                self.pos += 1 + sign;
                self.digits();
            }
        }
        let text = &self.src[start..self.pos];
        let span = Span::new(start, self.pos);
        let v: f64 = text
            .parse()
            .map_err(|_| ExprError::new(ErrorKind::InvalidNumber(text.to_string()), span))?;
        self.push(Tok::Number(v), start);
        Ok(())
    }

    fn ident(&mut self) -> Result<(), ExprError> {
        let start = self.pos;
        let hashed = self.eat('#');
        let name_start = self.pos;
        match self.peek() {
            Some(c) if c == '_' || c.is_alphabetic() => {}
            _ => {
                let span = Span::new(start, self.pos);
                return Err(ExprError::new(ErrorKind::UnexpectedChar('#'), span));
            }
        }
        while let Some(c) = self.peek() {
            if c == '_' || c.is_alphanumeric() {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
        let name = self.src[name_start..self.pos].to_string();
        self.push(Tok::Ident { name, hashed }, start);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(s: &str) -> Vec<Tok> {
        tokenize(s).unwrap().into_iter().map(|t| t.tok).collect()
    }

    #[test]
    fn numbers() {
        assert_eq!(toks("1e-3"), vec![Tok::Number(1e-3), Tok::Eof]);
        assert_eq!(toks(".5"), vec![Tok::Number(0.5), Tok::Eof]);
        assert_eq!(toks("2.5E+2"), vec![Tok::Number(250.0), Tok::Eof]);
        assert_eq!(toks("3."), vec![Tok::Number(3.0), Tok::Eof]);
    }

    #[test]
    fn exponent_needs_digits() {
        let t = toks("2em");
        assert_eq!(t[0], Tok::Number(2.0));
        assert_eq!(t[1], Tok::Ident { name: "em".into(), hashed: false });
    }

    #[test]
    fn idents_and_symbols() {
        let t = toks("#width*2\"+30°");
        assert_eq!(t[0], Tok::Ident { name: "width".into(), hashed: true });
        assert_eq!(t[3], Tok::UnitSymbol("\""));
        assert_eq!(t[6], Tok::UnitSymbol("°"));
    }

    #[test]
    fn operators() {
        assert_eq!(
            toks("<= >= == != && || ** !"),
            vec![Tok::Le, Tok::Ge, Tok::EqEq, Tok::Ne, Tok::AndAnd, Tok::OrOr, Tok::Caret, Tok::Bang, Tok::Eof]
        );
    }

    #[test]
    fn spans() {
        let t = tokenize("  #ab + 1").unwrap();
        assert_eq!(t[0].span, Span::new(2, 5));
        assert_eq!(t[2].span, Span::new(8, 9));
    }

    #[test]
    fn bad_char() {
        let e = tokenize("1 $ 2").unwrap_err();
        assert_eq!(e.kind, ErrorKind::UnexpectedChar('$'));
        assert_eq!(e.span, Span::new(2, 3));
        assert!(tokenize("a = b").is_err());
        assert!(tokenize("# x").is_err());
    }
}
