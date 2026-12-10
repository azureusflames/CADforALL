//! Rewriting variable references inside expression text.

use crate::lexer::{Tok, tokenize};

/// Replace references to `old` with `new` in `src`, preserving `#` prefixes.
/// Works token-wise so it also handles expressions that do not fully parse.
/// Returns `None` when `src` does not reference `old` (or cannot be tokenized).
pub(crate) fn rename_in(src: &str, old: &str, new: &str) -> Option<String> {
    let toks = tokenize(src).ok()?;
    let mut out = src.to_string();
    let mut changed = false;
    for (i, t) in toks.iter().enumerate().rev() {
        let Tok::Ident { name, hashed } = &t.tok else { continue };
        let is_call = toks.get(i + 1).is_some_and(|n| n.tok == Tok::LParen);
        if name != old || is_call {
            continue;
        }
        let rep = if *hashed { format!("#{new}") } else { new.to_string() };
        out.replace_range(t.span.start..t.span.end, &rep);
        changed = true;
    }
    changed.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites() {
        assert_eq!(rename_in("#w * 2 + w", "w", "width").unwrap(), "#width * 2 + width");
        assert_eq!(rename_in("ww + w2", "w", "x"), None);
        assert_eq!(rename_in("max(max, 1)", "max", "m2").unwrap(), "max(m2, 1)");
        assert_eq!(rename_in("w +", "w", "x").unwrap(), "x +");
    }
}
