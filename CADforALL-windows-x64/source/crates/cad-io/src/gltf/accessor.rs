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

const MAX_ACCESSOR_VALUES: usize = 64_000_000;

/// Decode accessor `idx` into f64 values (`count * components`).
pub fn read_accessor(doc: &Value, buffers: &[Vec<u8>], idx: usize) -> Result<(Vec<f64>, usize)> {
    let a = doc["accessors"].get(idx).ok_or_else(|| err(format!("accessor {idx} missing")))?;
    let ct = a["componentType"].as_u64().unwrap_or(0);
    let cs = comp_size(ct).ok_or_else(|| err("bad componentType"))?;
    let nc = type_count(a["type"].as_str().unwrap_or("")).ok_or_else(|| err("bad accessor type"))?;
    let count = usize::try_from(a["count"].as_u64().unwrap_or(0)).map_err(|_| err("accessor count overflow"))?;
    let total = count.checked_mul(nc).ok_or_else(|| err("accessor count overflow"))?;
    if total > MAX_ACCESSOR_VALUES {
        return Err(err("accessor count exceeds limit"));
    }
    let Some(bv) = a["bufferView"].as_u64() else {
        return Ok((vec![0.0; total], nc)); // all zeros per spec
    };
    let bv_idx = usize::try_from(bv).map_err(|_| err("bufferView missing"))?;
    let v = doc["bufferViews"].get(bv_idx).ok_or_else(|| err("bufferView missing"))?;
    let buf_idx = usize::try_from(v["buffer"].as_u64().unwrap_or(0)).map_err(|_| err("buffer missing"))?;
    let buf = buffers.get(buf_idx).ok_or_else(|| err("buffer missing"))?;
    let bv_off = usize::try_from(v["byteOffset"].as_u64().unwrap_or(0)).map_err(|_| err("byteOffset overflow"))?;
    let bv_len = v["byteLength"].as_u64().map(|n| usize::try_from(n).map_err(|_| err("byteLength overflow"))).transpose()?;
    let limit = match bv_len {
        Some(len) => {
            let bv_end = bv_off.checked_add(len).ok_or_else(|| err("bufferView overflow"))?;
            if bv_end > buf.len() {
                return Err(err("bufferView exceeds buffer"));
            }
            bv_end
        }
        None => {
            if bv_off > buf.len() {
                return Err(err("bufferView exceeds buffer"));
            }
            buf.len()
        }
    };
    let a_off = usize::try_from(a["byteOffset"].as_u64().unwrap_or(0)).map_err(|_| err("byteOffset overflow"))?;
    let base = bv_off.checked_add(a_off).ok_or_else(|| err("accessor offset overflow"))?;
    let elem = cs.checked_mul(nc).ok_or_else(|| err("accessor element overflow"))?;
    let stride = match v["byteStride"].as_u64() {
        Some(s) if s > 0 => {
            let st = usize::try_from(s).map_err(|_| err("byteStride overflow"))?;
            if st < elem {
                return Err(err("byteStride smaller than element"));
            }
            st
        }
        _ => elem,
    };
    if count > 0 {
        let span = (count - 1)
            .checked_mul(stride)
            .and_then(|s| s.checked_add(elem))
            .ok_or_else(|| err("accessor span overflow"))?;
        let end = base.checked_add(span).ok_or_else(|| err("accessor end overflow"))?;
        if end > limit {
            return Err(err("accessor exceeds buffer"));
        }
    }
    let mut out = Vec::with_capacity(total);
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
