//! JSON persistence in the OS config directory (no personal data is stored).

use serde::{de::DeserializeOwned, Serialize};
use std::path::{Path, PathBuf};

/// Per-OS config dir, e.g. `~/.config/cadforall` or `%APPDATA%\CADforALL\config`.
/// The env var `CADFORALL_CONFIG_DIR` overrides it (useful for tests/portable installs).
pub fn config_dir() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("CADFORALL_CONFIG_DIR") {
        return Some(PathBuf::from(p));
    }
    directories::ProjectDirs::from("org", "CADforALL", "CADforALL").map(|d| d.config_dir().to_path_buf())
}

pub fn config_file(name: &str) -> Option<PathBuf> {
    config_dir().map(|d| d.join(name))
}

pub fn load_json<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    let s = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&s).map_err(|e| format!("{}: {e}", path.display()))
}

/// Write atomically (temp file + rename).
pub fn save_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let s = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, s).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_in_temp_dir() {
        let dir = std::env::temp_dir().join(format!("cadforall-test-{}", std::process::id()));
        let p = dir.join("x.json");
        save_json(&p, &vec![1, 2, 3]).unwrap();
        let v: Vec<i32> = load_json(&p).unwrap();
        assert_eq!(v, vec![1, 2, 3]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
