//! Part 21 tokenizer.

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ref(u64),
    Eq,
    LParen,
    RParen,
    Comma,
    Semi,
    Str(String),
    Enum(String),
    Int(i64),
    Real(f64),
    Kw(String),
    Dollar,
    Star,
    /// Unknown byte or malformed token (the parser resynchronises).
    Bad,
}

pub struct Lexer<'a> {
    s: &'a [u8],
    pub pos: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(s: &'a str) -> Self {
        Lexer { s: s.as_bytes(), pos: 0 }
    }

    fn skip_ws(&mut self) {
        loop {
            while self.pos < self.s.len() && self.s[self.pos].is_ascii_whitespace() {
                self.pos += 1;
            }
            if self.s[self.pos..].starts_with(b"/*") {
                match find(&self.s[self.pos + 2..], b"*/") {
                    Some(e) => self.pos += 2 + e + 2,
                    None => self.pos = self.s.len(),
                }
            } else {
                return;
            }
        }
    }

    pub fn next_tok(&mut self) -> Option<Tok> {
        self.skip_ws();
        let c = *self.s.get(self.pos)?;
        self.pos += 1;
        Some(match c {
            b'=' => Tok::Eq,
            b'(' => Tok::LParen,
            b')' => Tok::RParen,
            b',' => Tok::Comma,
            b';' => Tok::Semi,
            b'$' => Tok::Dollar,
            b'*' => Tok::Star,
            b'#' => {
                let st = self.pos;
                while self.pos < self.s.len() && self.s[self.pos].is_ascii_digit() {
                    self.pos += 1;
                }
                std::str::from_utf8(&self.s[st..self.pos]).ok().and_then(|t| t.parse().ok()).map(Tok::Ref).unwrap_or(Tok::Bad)
            }
            b'\'' => self.string(),
            b'"' => {
                // Binary literal: skip.
                while self.pos < self.s.len() && self.s[self.pos] != b'"' {
                    self.pos += 1;
                }
                if self.pos < self.s.len() {
                    self.pos += 1;
                    Tok::Str(String::new())
                } else {
                    Tok::Bad
                }
            }
            b'.' if self.s.get(self.pos).is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_') => {
                let st = self.pos;
                while self.pos < self.s.len() && self.s[self.pos] != b'.' && self.s[self.pos] != b';' {
                    self.pos += 1;
                }
                let t = String::from_utf8_lossy(&self.s[st..self.pos]).trim().to_ascii_uppercase();
                if self.s.get(self.pos) == Some(&b'.') {
                    self.pos += 1;
                }
                Tok::Enum(t)
            }
            b'0'..=b'9' | b'-' | b'+' | b'.' => self.number(),
            c if c.is_ascii_alphabetic() || c == b'_' || c == b'!' => {
                let st = self.pos - 1;
                while self.pos < self.s.len() && (self.s[self.pos].is_ascii_alphanumeric() || self.s[self.pos] == b'_' || self.s[self.pos] == b'-') {
                    self.pos += 1;
                }
                Tok::Kw(String::from_utf8_lossy(&self.s[st..self.pos]).to_ascii_uppercase())
            }
            _ => Tok::Bad,
        })
    }

    fn number(&mut self) -> Tok {
        let st = self.pos - 1;
        while self.pos < self.s.len() && matches!(self.s[self.pos], b'0'..=b'9' | b'.' | b'E' | b'e' | b'+' | b'-') {
            self.pos += 1;
        }
        let t = String::from_utf8_lossy(&self.s[st..self.pos]);
        let is_real = t.contains(['.', 'E', 'e']);
        if is_real {
            let fixed = t.replace(".E", ".0E").replace(".e", ".0e");
            let fixed = if fixed.ends_with('.') { format!("{fixed}0") } else { fixed };
            fixed.parse().map(Tok::Real).unwrap_or(Tok::Bad)
        } else {
            t.parse().map(Tok::Int).or_else(|_| t.parse::<f64>().map(Tok::Real)).unwrap_or(Tok::Bad)
        }
    }

    fn string(&mut self) -> Tok {
        let mut raw = Vec::new();
        loop {
            let Some(&c) = self.s.get(self.pos) else { return Tok::Bad };
            self.pos += 1;
            if c == b'\'' {
                if self.s.get(self.pos) == Some(&b'\'') {
                    raw.push(b'\'');
                    self.pos += 1;
                    continue;
                }
                break;
            }
            if c != b'\n' && c != b'\r' {
                raw.push(c);
            }
        }
        Tok::Str(decode_string(&String::from_utf8_lossy(&raw)))
    }
}

fn find(h: &[u8], n: &[u8]) -> Option<usize> {
    h.windows(n.len()).position(|w| w == n)
}

/// Decode Part 21 control directives `\X2\…\X0\`, `\X\HH`, `\S\c`.
pub fn decode_string(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < b.len() {
        if b[i..].starts_with(b"\\X2\\") || b[i..].starts_with(b"\\X4\\") {
            let w = if b[i + 2] == b'2' { 4 } else { 8 };
            i += 4;
            while i + w <= b.len()
                && !b[i..].starts_with(b"\\X0\\")
                && b[i..i + w].iter().all(u8::is_ascii_hexdigit)
            {
                let cp = std::str::from_utf8(&b[i..i + w]).ok().and_then(|h| u32::from_str_radix(h, 16).ok());
                out.extend(cp.and_then(char::from_u32));
                i += w;
            }
            if b[i..].starts_with(b"\\X0\\") {
                i += 4;
            }
        } else if b[i..].starts_with(b"\\X\\")
            && i + 5 <= b.len()
            && b[i + 3].is_ascii_hexdigit()
            && b[i + 4].is_ascii_hexdigit()
        {
            let cp = std::str::from_utf8(&b[i + 3..i + 5]).ok().and_then(|h| u32::from_str_radix(h, 16).ok());
            out.extend(cp.and_then(char::from_u32));
            i += 5;
        } else if b[i..].starts_with(b"\\S\\") && i + 4 <= b.len() && b[i + 3] < 128 {
            out.extend(char::from_u32(b[i + 3] as u32 + 128));
            i += 4;
        } else if b[i..].starts_with(b"\\\\") {
            out.push('\\');
            i += 2;
        } else {
            let ch_len = s[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
            out.push_str(&s[i..i + ch_len]);
            i += ch_len;
        }
    }
    out
}
