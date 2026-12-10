//! Recursive-descent parser over the token stream.

use super::lexer::{Lexer, Tok};
use super::value::{Entity, StepFile, Value};
use crate::{IoError, Result};

const MAX_DEPTH: usize = 200;

struct P<'a> {
    lx: Lexer<'a>,
    peeked: Option<Tok>,
    /// The last consumed token was `;` (so error recovery must not skip further).
    at_semi: bool,
}

impl<'a> P<'a> {
    fn next(&mut self) -> Option<Tok> {
        let t = self.peeked.take().or_else(|| self.lx.next_tok());
        self.at_semi = t == Some(Tok::Semi);
        t
    }
    fn peek(&mut self) -> Option<&Tok> {
        if self.peeked.is_none() {
            self.peeked = self.lx.next_tok();
        }
        self.peeked.as_ref()
    }
    fn skip_to_semi(&mut self) {
        if self.at_semi {
            self.at_semi = false;
            return;
        }
        while let Some(t) = self.next() {
            if t == Tok::Semi {
                return;
            }
        }
    }

    /// After an opening parenthesis: values until the matching `)`.
    fn list(&mut self, depth: usize) -> Option<Vec<Value>> {
        if depth > MAX_DEPTH {
            return None;
        }
        let mut out = Vec::new();
        if self.peek() == Some(&Tok::RParen) {
            self.next();
            return Some(out);
        }
        loop {
            out.push(self.value(depth)?);
            match self.next()? {
                Tok::Comma => continue,
                Tok::RParen => return Some(out),
                _ => return None,
            }
        }
    }

    fn value(&mut self, depth: usize) -> Option<Value> {
        Some(match self.next()? {
            Tok::Ref(r) => Value::Ref(r),
            Tok::Int(i) => Value::Int(i),
            Tok::Real(r) => Value::Real(r),
            Tok::Str(s) => Value::Str(s),
            Tok::Enum(e) => Value::Enum(e),
            Tok::Dollar => Value::Null,
            Tok::Star => Value::Derived,
            Tok::LParen => Value::List(self.list(depth + 1)?),
            Tok::Kw(k) => {
                if self.next()? != Tok::LParen {
                    return None;
                }
                Value::Typed(k, self.list(depth + 1)?)
            }
            _ => return None,
        })
    }

    /// `KW(args)` or `(KW(args) KW(args) ...)`, without the trailing `;`.
    fn instance(&mut self) -> Option<Vec<(String, Vec<Value>)>> {
        match self.next()? {
            Tok::Kw(k) => {
                if self.next()? != Tok::LParen {
                    return None;
                }
                Some(vec![(k, self.list(1)?)])
            }
            Tok::LParen => {
                let mut parts = Vec::new();
                loop {
                    match self.next()? {
                        Tok::RParen => return (!parts.is_empty()).then_some(parts),
                        Tok::Kw(k) => {
                            if self.next()? != Tok::LParen {
                                return None;
                            }
                            parts.push((k, self.list(1)?));
                        }
                        _ => return None,
                    }
                }
            }
            _ => None,
        }
    }
}

/// Parse a complete Part 21 file.
pub fn parse(text: &str) -> Result<StepFile> {
    let mut p = P { lx: Lexer::new(text), peeked: None, at_semi: false };
    let mut f = StepFile::default();
    let mut saw_iso = false;
    let mut saw_data = false;
    while let Some(t) = p.next() {
        match t {
            Tok::Kw(k) if k == "ISO-10303-21" => {
                saw_iso = true;
                p.skip_to_semi();
            }
            Tok::Kw(k) if k == "HEADER" => {
                p.skip_to_semi();
                header(&mut p, &mut f);
            }
            Tok::Kw(k) if k == "DATA" => {
                p.skip_to_semi();
                saw_data = true;
                data(&mut p, &mut f);
            }
            Tok::Semi => {}
            _ => p.skip_to_semi(),
        }
    }
    if !saw_iso && !saw_data {
        return Err(IoError::parse("STEP", "not an ISO-10303-21 file"));
    }
    Ok(f)
}

fn header(p: &mut P, f: &mut StepFile) {
    loop {
        match p.peek() {
            None => return,
            Some(Tok::Kw(k)) if k == "ENDSEC" => {
                p.skip_to_semi();
                return;
            }
            _ => {}
        }
        match p.instance() {
            Some(mut parts) if parts.len() == 1 => {
                f.header.push(parts.remove(0));
                p.skip_to_semi();
            }
            _ => p.skip_to_semi(),
        }
    }
}

fn data(p: &mut P, f: &mut StepFile) {
    loop {
        match p.next() {
            None => return,
            Some(Tok::Kw(k)) if k == "ENDSEC" => {
                p.skip_to_semi();
                return;
            }
            Some(Tok::Ref(id)) => {
                let ok = p.next() == Some(Tok::Eq);
                match (ok, ok.then(|| p.instance()).flatten()) {
                    (true, Some(parts)) => {
                        if p.peek() == Some(&Tok::Semi) {
                            p.next();
                        } else {
                            p.skip_to_semi();
                        }
                        f.entities.insert(id, Entity { id, parts });
                    }
                    _ => {
                        f.errors += 1;
                        p.skip_to_semi();
                    }
                }
            }
            Some(Tok::Semi) => {}
            Some(_) => {
                f.errors += 1;
                p.skip_to_semi();
            }
        }
    }
}
