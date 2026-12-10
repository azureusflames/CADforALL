//! The bundled Liberation font families (SIL Open Font License 1.1).

/// Default family of new text.
pub const BUILTIN_DEFAULT: &str = "Liberation Sans";

macro_rules! font {
    ($f:literal) => {
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts/liberation/", $f))
    };
}

/// (family, [regular, bold, italic, bold italic]).
type Family = (&'static str, [&'static [u8]; 4]);

static FAMILIES: [Family; 3] = [
    (
        "Liberation Sans",
        [
            font!("LiberationSans-Regular.ttf"),
            font!("LiberationSans-Bold.ttf"),
            font!("LiberationSans-Italic.ttf"),
            font!("LiberationSans-BoldItalic.ttf"),
        ],
    ),
    (
        "Liberation Serif",
        [
            font!("LiberationSerif-Regular.ttf"),
            font!("LiberationSerif-Bold.ttf"),
            font!("LiberationSerif-Italic.ttf"),
            font!("LiberationSerif-BoldItalic.ttf"),
        ],
    ),
    (
        "Liberation Mono",
        [
            font!("LiberationMono-Regular.ttf"),
            font!("LiberationMono-Bold.ttf"),
            font!("LiberationMono-Italic.ttf"),
            font!("LiberationMono-BoldItalic.ttf"),
        ],
    ),
];

/// Names of the bundled families.
pub fn builtin_families() -> Vec<&'static str> {
    FAMILIES.iter().map(|f| f.0).collect()
}

/// Bytes of a bundled face when `name` names a builtin family (case-insensitive;
/// "sans", "serif", "mono" and "" are accepted as short names).
pub(crate) fn builtin_face(name: &str, bold: bool, italic: bool) -> Option<&'static [u8]> {
    let n = name.trim().to_ascii_lowercase();
    let fam = FAMILIES.iter().find(|(f, _)| {
        let f = f.to_ascii_lowercase();
        n == f || f.strip_prefix("liberation ").is_some_and(|s| s == n) || (n.is_empty() && f == "liberation sans")
    })?;
    Some(fam.1[usize::from(bold) + 2 * usize::from(italic)])
}
