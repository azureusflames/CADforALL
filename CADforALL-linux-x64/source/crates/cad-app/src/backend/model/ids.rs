//! Opaque scene / tree id namespaces used by the model backend.
//!
//! * Scene body ids: real bodies use `BodyId.0` (< 2^56); sketch-region fill
//!   bodies use [`REGION_BODY`] | sketch feature id.
//! * Scene plane ids: Top/Front/Right = 1/2/3, construction planes
//!   [`PLANE_FEATURE`] | feature id.
//! * Construction axes are drawn as one-line sketch overlays with id
//!   [`AXIS_SKETCH`] | feature id (entity 0).
//! * Tree ids: features use the feature id; parts [`PART_TREE`] | body id;
//!   fixed items (origin + default planes) [`FIXED_TREE`] + n.

use cad_model::{BodyId, FeatureId, PlaneRef};

pub const PART_TREE: u64 = 1 << 57;
pub const FIXED_TREE: u64 = 1 << 58;
pub const AXIS_SKETCH: u64 = 1 << 59;
pub const PLANE_FEATURE: u64 = 1 << 60;
pub const REGION_BODY: u64 = 1 << 61;
/// Scene ids of preview bodies (not pickable).
pub const PREVIEW_BODY: u64 = 1 << 62;
/// Synthetic body id used for stored 3D coordinate selections (`BodyId(0)`)
/// whose original body vertex is no longer present in the viewport.
pub const STORED_POINT_BODY: u64 = 1 << 63;
const NS_MASK: u64 = PART_TREE | FIXED_TREE | AXIS_SKETCH | PLANE_FEATURE | REGION_BODY | PREVIEW_BODY | STORED_POINT_BODY;

pub const TREE_ORIGIN: u64 = FIXED_TREE;
pub const TREE_TOP: u64 = FIXED_TREE + 1;
pub const TREE_FRONT: u64 = FIXED_TREE + 2;
pub const TREE_RIGHT: u64 = FIXED_TREE + 3;
/// Number of fixed items at the top of the feature tree.
pub const FIXED_COUNT: usize = 4;

pub const PLANE_TOP: u64 = 1;
pub const PLANE_FRONT: u64 = 2;
pub const PLANE_RIGHT: u64 = 3;

fn strip(id: u64, ns: u64) -> Option<u64> {
    (id & NS_MASK == ns).then_some(id & !NS_MASK)
}

pub fn region_body(sketch: FeatureId) -> u64 {
    REGION_BODY | sketch.0
}
pub fn region_sketch(scene_body: u64) -> Option<FeatureId> {
    strip(scene_body, REGION_BODY).map(FeatureId)
}
pub fn preview_body(body: BodyId) -> u64 {
    PREVIEW_BODY | body.0
}
/// A real model body (not a region / preview body).
pub fn model_body(scene_body: u64) -> Option<BodyId> {
    (scene_body & NS_MASK == 0).then_some(BodyId(scene_body))
}

pub fn axis_sketch(axis: FeatureId) -> u64 {
    AXIS_SKETCH | axis.0
}
pub fn axis_feature(sketch_id: u64) -> Option<FeatureId> {
    strip(sketch_id, AXIS_SKETCH).map(FeatureId)
}

pub fn plane_scene_id(p: &PlaneRef) -> Option<u64> {
    match p {
        PlaneRef::Top => Some(PLANE_TOP),
        PlaneRef::Front => Some(PLANE_FRONT),
        PlaneRef::Right => Some(PLANE_RIGHT),
        PlaneRef::Feature(f) => Some(PLANE_FEATURE | f.0),
        PlaneRef::Face(_) => None,
    }
}
pub fn plane_ref(scene_plane: u64) -> Option<PlaneRef> {
    match scene_plane {
        PLANE_TOP => Some(PlaneRef::Top),
        PLANE_FRONT => Some(PlaneRef::Front),
        PLANE_RIGHT => Some(PlaneRef::Right),
        id => strip(id, PLANE_FEATURE).map(|f| PlaneRef::Feature(FeatureId(f))),
    }
}

pub fn part_tree(body: BodyId) -> u64 {
    PART_TREE | body.0
}
pub fn tree_part(id: u64) -> Option<BodyId> {
    strip(id, PART_TREE).map(BodyId)
}
/// A history feature id (not a part / fixed item).
pub fn tree_feature(id: u64) -> Option<FeatureId> {
    (id & NS_MASK == 0).then_some(FeatureId(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namespaces_roundtrip_and_are_disjoint() {
        let f = FeatureId(42);
        assert_eq!(region_sketch(region_body(f)), Some(f));
        assert_eq!(model_body(region_body(f)), None);
        assert_eq!(model_body(7), Some(BodyId(7)));
        // imported bodies use bit 48 — still a model body
        assert_eq!(model_body(5 + (1 << 48)), Some(BodyId(5 + (1 << 48))));
        assert_eq!(axis_feature(axis_sketch(f)), Some(f));
        assert_eq!(axis_feature(42), None);
        for p in [PlaneRef::Top, PlaneRef::Front, PlaneRef::Right, PlaneRef::Feature(f)] {
            assert_eq!(plane_ref(plane_scene_id(&p).unwrap()), Some(p));
        }
        assert_eq!(tree_part(part_tree(BodyId(9))), Some(BodyId(9)));
        assert_eq!(tree_feature(part_tree(BodyId(9))), None);
        assert_eq!(tree_feature(TREE_TOP), None);
        assert_eq!(tree_feature(12), Some(FeatureId(12)));
    }
}
