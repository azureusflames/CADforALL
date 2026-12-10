//! Accessor decoding.

use crate::{IoError, Result};
use serde_json::Value;

fn err(msg: impl Into<String>) -> IoError {
    IoError::parse("glTF", msg)
}

fn comp_size(ct: u64) -> Option<usize> {
    Some(match ct {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        5125 | 5126 => 4,
        _ => return None,
    })
}

fn type_count(t: &str) -> Option<usize> {
    Some(match t {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        "MAT4" => 16,
        _ => return None,
    })
}

/// Decode accessor `idx` into f64 values (`count * components`).
pub fn read_accessor(doc: &Value, buffers: &[Vec<u8>], idx: usize) -> Result<(Vec<f64>, usize)> {
    let a = doc["accessors"].get(idx).ok_or_else(|| err(format!("accessor {idx} missing")))?;
    let ct = a["componentType"].as_u64().unwrap_or(0);
    let cs = comp_size(ct).ok_or_else(|| err("bad componentType"))?;
    let nc = type_count(a["type"].as_str().unwrap_or("")).ok_or_else(|| err("bad accessor type"))?;
    let count = a["count"].as_u64().unwrap_or(0) as usize;
    let Some(bv) = a["bufferView"].as_u64() else {
        return Ok((vec![0.0; count * nc], nc)); // all zeros per spec
    };
    let v = doc["bufferViews"].get(bv as usize).ok_or_else(|| err("bufferView missing"))?;
    let buf = buffers.get(v["buffer"].as_u64().unwrap_or(0) as usize).ok_or_else(|| err("buffer missing"))?;
    let base = v["byteOffset"].as_u64().unwrap_or(0) as usize + a["byteOffset"].as_u64().unwrap_or(0) as usize;
    let stride = v["byteStride"].as_u64().map(|s| s as usize).filter(|&s| s > 0).unwrap_or(cs * nc);
    let elem = cs * nc;
    let end = count.checked_sub(1).map(|c| base + c * stride + elem).unwrap_or(base);
    if count > 0 && end > buf.len() {
        return Err(err("accessor exceeds buffer"));
    }
    let mut out = Vec::with_capacity(count * nc);
    for i in 0..count {
        for k in 0..nc {
            let o = base + i * stride + k * cs;
            let b = &buf[o..o + cs];
            out.push(match ct {
                5120 => b[0] as i8 as f64,
                5121 => b[0] as f64,
                5122 => i16::from_le_bytes([b[0], b[1]]) as f64,
                5123 => u16::from_le_bytes([b[0], b[1]]) as f64,
                5125 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
                _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
            });
        }
    }
    Ok((out, nc))
}
