use super::*;
use crate::backend::model::demo_model;
use crate::backend::model::ids;
use crate::backend::model::refmap::RefMap;
use crate::scene::SceneRef;
use cad_model::Selection;

fn inputs<'a>(s: &'a cad_model::Session, hidden: &'a HashSet<u64>) -> SceneInputs<'a> {
    let st = &s.doc.studios[0];
    SceneInputs { base: s.result(st.id).unwrap(), preview: None, studio: st, hidden, editing_sketch: None, show_regions: true }
}

#[test]
fn demo_scene_contents_and_cache() {
    let s = demo_model::build();
    let hidden = HashSet::new();
    let mut cache = TessCache::default();
    let scene = build(&inputs(&s, &hidden), &mut cache);
    let real: Vec<_> = scene.bodies.iter().filter(|b| ids::model_body(b.id).is_some()).collect();
    assert_eq!(real.len(), 1);
    assert!(!real[0].edges.is_empty());
    let regions: Vec<_> = scene.bodies.iter().filter(|b| ids::region_sketch(b.id).is_some()).collect();
    assert_eq!(regions.len(), 2, "two sketches with regions");
    assert!(regions.iter().all(|b| b.opacity < 1.0 && b.pickable));
    assert_eq!(scene.planes.len(), 3);
    assert_eq!(scene.sketches.len(), 2);
    assert_eq!(cache.computed, 1);
    let _ = build(&inputs(&s, &hidden), &mut cache);
    assert_eq!(cache.computed, 1, "unchanged bodies are not re-tessellated");
}

#[test]
fn hidden_items_and_editing_sketch() {
    let s = demo_model::build();
    let sk = s.doc.studios[0].features[0].id;
    let hidden: HashSet<u64> = [ids::TREE_TOP, sk.0].into_iter().collect();
    let mut cache = TessCache::default();
    let mut inp = inputs(&s, &hidden);
    inp.editing_sketch = None;
    let scene = build(&inp, &mut cache);
    assert!(!scene.planes[0].visible && scene.planes[1].visible);
    assert!(!scene.sketches.iter().find(|o| o.id == sk.0).unwrap().visible);
    assert!(scene.body(ids::region_body(sk)).is_none());
}

#[test]
fn ref_mapping_roundtrip() {
    let s = demo_model::build();
    let hidden = HashSet::new();
    let mut cache = TessCache::default();
    let scene = build(&inputs(&s, &hidden), &mut cache);
    let state = s.result(s.doc.studios[0].id).unwrap();
    let map = RefMap::new(state, &cache);
    let body = scene.bodies.iter().find(|b| ids::model_body(b.id).is_some()).unwrap();
    for face in 0..3u32 {
        let r = SceneRef::Face { body: body.id, face };
        let sel = map.to_model(&r).unwrap();
        assert!(matches!(sel, Selection::Face(_)));
        assert_eq!(map.to_scene(&sel), Some(r));
    }
    let e = SceneRef::Edge { body: body.id, edge: 2 };
    let sel = map.to_model(&e).unwrap();
    assert_eq!(map.to_scene(&sel), Some(e));
    let sk = s.doc.studios[0].features[0].id;
    let reg = SceneRef::Face { body: ids::region_body(sk), face: 0 };
    let sel = map.to_model(&reg).unwrap();
    assert!(matches!(sel, Selection::Region(r) if r.sketch == sk));
    assert_eq!(map.to_scene(&sel), Some(reg));
    assert_eq!(map.to_model(&SceneRef::Plane(ids::PLANE_FRONT)), Some(Selection::Plane(cad_model::PlaneRef::Front)));
}

#[test]
fn preview_bodies_are_not_pickable() {
    let s = demo_model::build();
    let st = &s.doc.studios[0];
    let empty = cad_model::regen::RegenState::default();
    let hidden = HashSet::new();
    let inp = SceneInputs { base: &empty, preview: s.result(st.id), studio: st, hidden: &hidden, editing_sketch: None, show_regions: false };
    let scene = build(&inp, &mut TessCache::default());
    assert_eq!(scene.bodies.len(), 1);
    assert!(!scene.bodies[0].pickable);
}
