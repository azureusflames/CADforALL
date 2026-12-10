use super::*;
use crate::test_util::*;

#[test]
fn roundtrip_with_colors_and_face_ids() {
    let bodies = two_boxes();
    let out = write(&bodies, Some("x.mtl"));
    let mtl = out.mtl.expect("mtl");
    let opts = ObjReadOptions { materials: parse_mtl(&mtl), ..Default::default() };
    let r = read(&out.obj, &opts).unwrap();
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].mesh.triangles.len(), 12);
    assert_close(volume(&r[0].mesh), 6000.0, 1e-9);
    assert!(is_watertight(&r[1].mesh));
    let mut ids = r[0].mesh.face_ids.clone();
    ids.dedup();
    assert_eq!(ids.len(), 6);
    assert_eq!(r[1].color, Some([0.0, 0.5, 1.0, 1.0]));
}

#[test]
fn polygons_negative_indices_and_groups() {
    let src = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\ng a\nf -4/1/1 -3/2/1 -2/3/1 -1/4/1\ng b\nf 1 3 2\n";
    let r = read(src, &Default::default()).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].mesh.triangles.len(), 3);
    assert_eq!(r[0].mesh.face_ids, vec![0, 0, 1]);
    let r = read(src, &ObjReadOptions { group_mode: GroupMode::GroupsAsObjects, ..Default::default() }).unwrap();
    assert_eq!(r.len(), 2);
    assert!(read("v 0 0 0\nf 1 2 3\n", &Default::default()).is_err());
}

#[test]
fn truncated_never_panics() {
    let text = write(&two_boxes(), None).obj;
    for cut in (0..text.len()).step_by(13) {
        let _ = read(&text[..cut], &Default::default());
    }
}
