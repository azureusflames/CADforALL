//! Shared, interned image bytes with base64 serialisation.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// Image file bytes (PNG or JPEG) with a content key.
#[derive(Clone)]
pub struct ImageData {
    key: String,
    bytes: Arc<Vec<u8>>,
}

fn store() -> &'static Mutex<HashMap<String, Arc<Vec<u8>>>> {
    static S: OnceLock<Mutex<HashMap<String, Arc<Vec<u8>>>>> = OnceLock::new();
    S.get_or_init(Default::default)
}

thread_local! {
    static COMPACT: Cell<bool> = const { Cell::new(false) };
}

/// Run `f` with image bytes serialised as their key only. The bytes stay in a
/// process-wide store, so such JSON deserialises again in this process (used for
/// undo snapshots and change hashes; never for files).
pub fn with_compact_blobs<R>(f: impl FnOnce() -> R) -> R {
    struct Guard(bool);
    impl Drop for Guard {
        fn drop(&mut self) {
            COMPACT.with(|c| c.set(self.0));
        }
    }
    let _guard = Guard(COMPACT.with(|c| c.replace(true)));
    f()
}

fn content_key(b: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for x in b {
        h ^= u64::from(*x);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}-{}", b.len())
}

impl ImageData {
    pub fn new(bytes: Vec<u8>) -> Self {
        let key = content_key(&bytes);
        let mut s = store().lock().unwrap_or_else(|e| e.into_inner());
        let bytes = s.entry(key.clone()).or_insert_with(|| Arc::new(bytes)).clone();
        ImageData { key, bytes }
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn len(&self) -> usize {
        self.bytes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
    /// Content key (hash + length): equal keys = equal pictures.
    pub fn key(&self) -> &str {
        &self.key
    }
}

impl PartialEq for ImageData {
    fn eq(&self, o: &Self) -> bool {
        self.key == o.key
    }
}

impl std::fmt::Debug for ImageData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ImageData({} bytes)", self.bytes.len())
    }
}

#[derive(Serialize, Deserialize)]
struct Wire {
    key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    base64: Option<String>,
}

impl Serialize for ImageData {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let compact = COMPACT.with(|c| c.get());
        Wire { key: self.key.clone(), base64: (!compact).then(|| STANDARD.encode(self.bytes.as_slice())) }.serialize(s)
    }
}

impl<'de> Deserialize<'de> for ImageData {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let w = Wire::deserialize(d)?;
        match w.base64 {
            Some(b) => STANDARD.decode(b.as_bytes()).map(ImageData::new).map_err(D::Error::custom),
            None => {
                let s = store().lock().unwrap_or_else(|e| e.into_inner());
                let bytes = s.get(&w.key).cloned().ok_or_else(|| D::Error::custom(format!("image {} not in memory", w.key)))?;
                Ok(ImageData { key: w.key, bytes })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_and_compact_roundtrip() {
        let d = ImageData::new(vec![1, 2, 3, 250]);
        let full = serde_json::to_string(&d).unwrap();
        assert!(full.contains("base64"));
        let back: ImageData = serde_json::from_str(&full).unwrap();
        assert_eq!(back.bytes(), d.bytes());
        let compact = with_compact_blobs(|| serde_json::to_string(&d).unwrap());
        assert!(!compact.contains("base64"));
        let back2: ImageData = serde_json::from_str(&compact).unwrap();
        assert_eq!(back2, d);
        assert!(serde_json::from_str::<ImageData>(r#"{"key":"nope"}"#).is_err());
    }
}
