use cad_mesh::Mesh;
use serde::{Deserialize, Serialize};

/// An imported body, stored inline in the document (no external file links).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportFeature {
    pub source_name: String,
    pub bodies: Vec<(String, Mesh)>,
}
