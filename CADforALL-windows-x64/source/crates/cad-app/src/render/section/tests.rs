use super::*;
use crate::render::pick::Picker;
use crate::scene::{RenderBody, RenderEdge, RenderScene};
use crate::theme::Theme;
use cad_core::DVec3;

fn cube_scene() -> RenderScene {
    let mesh = cad_mesh::primitives::cuboid(DVec3::ZERO, DVec3::splat(10.0));
    let edge = RenderEdge { id: 1, points: vec![DVec3::new(0.0, 0.0, 10.0), DVec3::new(10.0, 0.0, 10.0)] };
    RenderScene { bodies: vec![RenderBody { id: 7, mesh, edges: vec![edge], ..Default::default() }], revision: 3, ..Default::default() }
}

fn cut_x(offset: f64) -> SectionView {
    let mut v = SectionView { enabled: true, ..Default::default() };
    v.planes = vec![SectionPlane { offset, ..SectionPlane::right() }];
    v
}

#[test]
fn caps_and_uniforms_follow_the_plane() {
    let scene = cube_scene();
    let mut rt = SectionRuntime::default();
    let view = cut_x(4.0);
    let (caps, lines) = rt.caps(&scene, &view, &Theme::default());
    assert!(!caps.data.is_empty() && !lines.data.is_empty());
    assert!((rt.cap_area - 100.0).abs() < 1e-9);
    assert!(caps.data.iter().all(|v| (v.pos[0] - 4.0).abs() < 1e-5 && v.normal == [1.0, 0.0, 0.0]));
    let (planes, info) = uniforms(&view, &scene);
    assert_eq!(info[0], 1.0);
    assert_eq!(planes[0], [1.0, 0.0, 0.0, 4.0]);
    // unchanged inputs: same buffers (no re-upload)
    let (caps2, _) = rt.caps(&scene, &view, &Theme::default());
    assert_eq!(caps.key, caps2.key);
    let (caps3, _) = rt.caps(&scene, &cut_x(6.0), &Theme::default());
    assert_ne!(caps.key, caps3.key);
    // disabled: nothing
    let off = SectionView::default();
    assert_eq!(uniforms(&off, &scene).1[0], 0.0);
    assert!(rt.caps(&scene, &off, &Theme::default()).0.data.is_empty());
}

#[test]
fn picking_ignores_cut_away_geometry() {
    let scene = cube_scene();
    let mut rt = SectionRuntime::default();
    let view = cut_x(4.0);
    let clipped = rt.pick_scene(&scene, &view).clone();
    let mut picker = Picker::default();
    // ray from +X: without the section it hits the x = 10 face
    let (o, d) = (DVec3::new(50.0, 5.0, 5.0), -DVec3::X);
    let full = picker.raycast(&scene, o, d).unwrap();
    assert!((full.3.x - 10.0).abs() < 1e-9);
    let cut = picker.raycast(&clipped, o, d).unwrap();
    assert!((cut.3.x - 4.0).abs() < 1e-9, "hits the cap at the cut");
    assert_eq!(cut.2, CAP_FACE);
    // the top edge is trimmed at x = 4
    let e = &clipped.bodies[0].edges[0];
    assert!(e.points.iter().all(|p| p.x <= 4.0 + 1e-9));
}
