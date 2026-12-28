//! The live-link connection file (`ai-link.json` in the config dir):
//! `{"port": 47820, "token": "<32 hex>"}`. Written by the GUI when "Allow
//! local AI control" is on, read by `cadforall-cli mcp --live`.

use serde::{Deserialize, Serialize};
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};

pub const LINK_FILE: &str = "ai-link.json";
pub const DEFAULT_PORT: u16 = 47820;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkInfo {
    pub port: u16,
    pub token: String,
}

/// Same config dir as the GUI (`CADFORALL_CONFIG_DIR` overrides).
pub fn config_dir() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("CADFORALL_CONFIG_DIR") {
        return Some(PathBuf::from(p));
    }
    directories::ProjectDirs::from("org", "CADforALL", "CADforALL").map(|d| d.config_dir().to_path_buf())
}

pub fn link_file() -> Option<PathBuf> {
    config_dir().map(|d| d.join(LINK_FILE))
}

/// 128-bit random token from the OS-seeded std hasher (no extra crates).
pub fn random_token() -> String {
    let mut s = String::new();
    for i in 0..2u64 {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(i);
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        h.write_u32(std::process::id());
        s.push_str(&format!("{:016x}", h.finish()));
    }
    s
}

/// Constant-time string comparison.
pub fn token_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Write the link file readable only by the current user (Unix: 0600 from creation).
pub fn write_link(path: &Path, info: &LinkInfo) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("json.tmp");
    let payload = serde_json::to_string_pretty(info).unwrap_or_default();
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
        f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        f.write_all(payload.as_bytes())?;
    }
    #[cfg(not(unix))]
    {
        std::fs::write(&tmp, payload)?;
    }
    std::fs::rename(&tmp, path)
}

pub fn read_link(path: &Path) -> Result<LinkInfo, String> {
    let s = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e} (is \"Allow local AI control\" enabled in the GUI?)", path.display()))?;
    serde_json::from_str(&s).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_random_and_compare() {
        let (a, b) = (random_token(), random_token());
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
        assert!(token_eq(&a, &a.clone()) && !token_eq(&a, &b) && !token_eq(&a, "x"));
    }
}
