//! Installed system fonts (for the font picker): scanned by file, no fontconfig.

use std::path::{Path, PathBuf};

/// One installed font file.
#[derive(Clone, Debug, PartialEq)]
pub struct SystemFont {
    /// File stem, e.g. "DejaVuSans-Bold".
    pub name: String,
    pub path: PathBuf,
}

/// Directories searched for installed fonts on this platform.
pub fn system_font_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if cfg!(windows) {
        let win = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Windows"));
        v.push(win.join("Fonts"));
        if let Some(l) = std::env::var_os("LOCALAPPDATA") {
            v.push(PathBuf::from(l).join("Microsoft").join("Windows").join("Fonts"));
        }
    } else if cfg!(target_os = "macos") {
        v.extend(["/System/Library/Fonts", "/Library/Fonts"].map(PathBuf::from));
    } else {
        v.extend(["/usr/share/fonts", "/usr/local/share/fonts"].map(PathBuf::from));
    }
    if let Some(h) = std::env::var_os("HOME") {
        let h = PathBuf::from(h);
        v.push(h.join(".local/share/fonts"));
        v.push(h.join(".fonts"));
        if cfg!(target_os = "macos") {
            v.push(h.join("Library/Fonts"));
        }
    }
    v
}

fn scan(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth > 0 {
                scan(&p, depth - 1, out);
            }
        } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| matches!(x.to_ascii_lowercase().as_str(), "ttf" | "otf")) {
            out.push(p);
        }
    }
}

/// All installed `.ttf`/`.otf` files, sorted by name. Only directory listings are
/// read (fast); the name is the file stem. Files are parsed when first used.
pub fn list_system_fonts() -> Vec<SystemFont> {
    let mut files = Vec::new();
    for d in system_font_dirs() {
        scan(&d, 4, &mut files);
    }
    let mut out: Vec<SystemFont> = files
        .into_iter()
        .filter_map(|p| {
            let name = p.file_stem()?.to_string_lossy().into_owned();
            Some(SystemFont { name, path: p })
        })
        .collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.path.cmp(&b.path)));
    out.dedup_by(|a, b| a.path == b.path);
    out
}
