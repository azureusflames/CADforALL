//! Resolving a font name/path + style to font bytes (cached).

use super::builtin::builtin_face;
use crate::TextError;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Font bytes ready for parsing plus what has to be synthesised.
#[derive(Clone)]
pub struct ResolvedFont {
    pub data: FontBytes,
    /// Italic requested but the font has no italic face: shear outlines instead.
    pub synthetic_italic: bool,
}

/// Static (bundled) or shared (loaded from disk) font data.
#[derive(Clone)]
pub enum FontBytes {
    Static(&'static [u8]),
    Shared(Arc<Vec<u8>>),
}

impl FontBytes {
    pub fn bytes(&self) -> &[u8] {
        match self {
            FontBytes::Static(b) => b,
            FontBytes::Shared(b) => b.as_slice(),
        }
    }
}

type FileCache = Mutex<HashMap<PathBuf, Option<Arc<Vec<u8>>>>>;

fn cache() -> &'static FileCache {
    static C: OnceLock<FileCache> = OnceLock::new();
    C.get_or_init(Default::default)
}

/// Read (and remember) a font file; `None` when missing or not a font.
fn load_file(p: &Path) -> Option<Arc<Vec<u8>>> {
    let mut c = cache().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(v) = c.get(p) {
        return v.clone();
    }
    let v = std::fs::read(p).ok().filter(|b| ttf_parser::Face::parse(b, 0).is_ok()).map(Arc::new);
    c.insert(p.to_path_buf(), v.clone());
    v
}

/// Candidate sibling files for a style ("Foo-Regular.ttf" → "Foo-Bold.ttf" …).
fn style_siblings(p: &Path, bold: bool, italic: bool) -> Vec<PathBuf> {
    let (Some(stem), Some(ext)) = (p.file_stem().and_then(|s| s.to_str()), p.extension().and_then(|s| s.to_str())) else {
        return vec![];
    };
    let base = ["-Regular", "Regular", "-Roman", "-Book", ""]
        .iter()
        .find_map(|suf| (!suf.is_empty()).then(|| stem.strip_suffix(suf)).flatten())
        .unwrap_or(stem);
    let sufs: &[&str] = match (bold, italic) {
        (true, true) => &["-BoldItalic", "-BoldOblique", "bi", "BI", "-Bold-Italic", "z"],
        (true, false) => &["-Bold", "bd", "b", "B"],
        (false, true) => &["-Italic", "-Oblique", "i", "I", "-It"],
        (false, false) => &[],
    };
    sufs.iter().map(|s| p.with_file_name(format!("{base}{s}.{ext}"))).collect()
}

fn is_native_italic(bytes: &[u8]) -> bool {
    ttf_parser::Face::parse(bytes, 0).is_ok_and(|f| f.is_italic() || f.is_oblique())
}

/// Resolve `font` (builtin family or file path) for the requested style.
pub fn resolve_font(font: &str, bold: bool, italic: bool) -> Result<ResolvedFont, TextError> {
    if let Some(b) = builtin_face(font, bold, italic) {
        return Ok(ResolvedFont { data: FontBytes::Static(b), synthetic_italic: false });
    }
    let path = Path::new(font.trim());
    if bold || italic {
        for sib in style_siblings(path, bold, italic) {
            if let Some(d) = load_file(&sib) {
                return Ok(ResolvedFont { data: FontBytes::Shared(d), synthetic_italic: false });
            }
        }
        if bold && italic {
            // fall back to the bold face with a synthetic slant unless it is already italic
            for sib in style_siblings(path, true, false) {
                if let Some(d) = load_file(&sib) {
                    let synth = !is_native_italic(d.as_slice());
                    return Ok(ResolvedFont { data: FontBytes::Shared(d), synthetic_italic: synth });
                }
            }
        }
    }
    if !path.exists() {
        return Err(TextError::FontNotFound(font.to_string()));
    }
    let d = load_file(path).ok_or_else(|| TextError::BadFont(font.to_string()))?;
    let synth = italic && !is_native_italic(d.as_slice());
    Ok(ResolvedFont { data: FontBytes::Shared(d), synthetic_italic: synth })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_names_resolve() {
        for n in ["Liberation Sans", "liberation serif", "mono", "", "Sans"] {
            let r = resolve_font(n, false, false).unwrap();
            assert!(ttf_parser::Face::parse(r.data.bytes(), 0).is_ok(), "{n}");
        }
        let b = resolve_font("Liberation Sans", true, true).unwrap();
        assert!(!b.synthetic_italic);
    }

    #[test]
    fn missing_file_is_an_error() {
        assert!(matches!(resolve_font("/nonexistent/x.ttf", false, false), Err(TextError::FontNotFound(_))));
    }

    #[test]
    fn siblings_of_regular() {
        let s = style_siblings(Path::new("/f/DejaVuSans-Regular.ttf"), true, false);
        assert_eq!(s[0], Path::new("/f/DejaVuSans-Bold.ttf"));
    }
}
