//! Mesh topology utilities: edge maps, closedness/manifoldness checks,
//! connected components (shells / bodies), feature edges and crease-aware
//! vertex normals.

mod components;
mod edges;
mod features;
mod manifold;
mod normals;
mod union_find;

pub use components::{connected_components, split_bodies, split_components, submesh};
pub use edges::{boundary_edges, boundary_loops, edge_key, is_closed, EdgeKey, EdgeMap};
pub use features::{feature_edges, FeatureEdge, BOUNDARY_FACE};
pub use manifold::{is_manifold, non_manifold_edges};
pub use normals::{face_normals, vertex_normals, ShadedMesh};
pub use union_find::UnionFind;
