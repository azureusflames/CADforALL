//! Stable string ids for faces and edges.
//!
//! `face:<body>:<16 hex>` / `edge:<body>:<16 hex>` where the hex is the
//! FNV hash of the persistent tag (ADR-004), so ids survive regeneration as
//! long as the generating geometry exists.

use crate::engine::Ctx;
use crate::protocol::{CmdError, CmdResult};
use cad_core::{EdgeTag, FaceTag};
use cad_model::{BodyId, EdgeRef, FaceRef};

pub fn face_id(body: BodyId, tag: FaceTag) -> String {
    format!("face:{}:{:016x}", body.0, tag.hash64())
}

pub fn edge_id(body: BodyId, tag: EdgeTag) -> String {
    format!("edge:{}:{:016x}", body.0, tag.hash64())
}

pub fn face_ref_id(f: &FaceRef) -> String {
    face_id(f.body, f.tag)
}

pub fn edge_ref_id(e: &EdgeRef) -> String {
    edge_id(e.body, e.tag)
}

/// Split `prefix:<body>:<hex>`.
fn split(s: &str, prefix: &str) -> Option<(BodyId, u64)> {
    let rest = s.trim().strip_prefix(prefix)?;
    let (b, h) = rest.split_once(':')?;
    Some((BodyId(b.parse().ok()?), u64::from_str_radix(h, 16).ok()?))
}

pub fn is_face_id(s: &str) -> bool {
    s.trim().starts_with("face:")
}

pub fn is_edge_id(s: &str) -> bool {
    s.trim().starts_with("edge:")
}

impl Ctx<'_> {
    pub fn resolve_face_id(&self, s: &str) -> CmdResult<FaceRef> {
        let (body, h) = split(s, "face:").ok_or_else(|| CmdError::bad(format!("\"{s}\" is not a face id (expected face:<body>:<hex>)")))?;
        let b = self.state().body(body).ok_or_else(|| CmdError::not_found(format!("face {s}: body {} does not exist (any more)", body.0)))?;
        b.solid
            .faces
            .iter()
            .find(|f| f.tag.hash64() == h)
            .map(|f| FaceRef { body, tag: f.tag })
            .ok_or_else(|| CmdError::not_found(format!("face {s} no longer exists")).with_hint("faces change when the model changes; call list_faces or use a selector"))
    }

    pub fn resolve_edge_id(&self, s: &str) -> CmdResult<EdgeRef> {
        let (body, h) = split(s, "edge:").ok_or_else(|| CmdError::bad(format!("\"{s}\" is not an edge id (expected edge:<body>:<hex>)")))?;
        let b = self.state().body(body).ok_or_else(|| CmdError::not_found(format!("edge {s}: body {} does not exist (any more)", body.0)))?;
        b.solid
            .edges
            .iter()
            .find(|e| e.tag.hash64() == h)
            .map(|e| EdgeRef { body, tag: e.tag })
            .ok_or_else(|| CmdError::not_found(format!("edge {s} no longer exists")).with_hint("edges change when the model changes; call list_edges or use a selector"))
    }
}
