use super::*;
use crate::test_util::*;
use cad_core::DVec3;

fn check(r: &[MeshBody]) {
    assert_eq!(r.len(), 2);
    let names: Vec<_> = r.iter().map(|b| b.name.as_str()).collect();
    assert!(names.contains(&"a") && names.contains(&"b"));
    let a = r.iter().find(|b| b.name == "a").unwrap();
    assert_eq!(a.mesh.triangles.len(), 12);
    assert!(is_watertight(&a.mesh));
    assert_close(volume(&a.mesh), 6000.0, 1e-5);
    let (lo, hi) = bbox(&a.mesh);
    assert!((lo - DVec3::ZERO).length() < 1e-4 && (hi - DVec3::new(10.0, 20.0, 30.0)).length() < 1e-4);
    assert_eq!(a.color, Some([1.0, 0.0, 0.0, 1.0]));
}

#[test]
fn glb_roundtrip() {
    let data = write_glb(&two_boxes()).unwrap();
    assert_eq!(&data[..4], b"glTF");
    assert_eq!(data.len() % 4, 0);
    check(&read_glb(&data).unwrap());
}

#[test]
fn gltf_embedded_roundtrip() {
    let mut bodies = two_boxes();
    bodies[1].transform = cad_core::DMat4::from_translation(DVec3::new(5.0, 0.0, 0.0));
    let text = write_gltf(&bodies).unwrap();
    assert!(text.contains("data:application/octet-stream;base64,"));
    let r = read_gltf(&text, &|_| None).unwrap();
    check(&r);
    let b = r.iter().find(|b| b.name == "b").unwrap();
    assert!((bbox(&b.mesh).0.x - 25.0).abs() < 1e-4);
}

#[test]
fn malformed_never_panics() {
    let data = write_glb(&two_boxes()).unwrap();
    for cut in (0..data.len()).step_by(29) {
        let _ = read_glb(&data[..cut]);
    }
    let text = write_gltf(&two_boxes()).unwrap();
    for cut in (0..text.len()).step_by(101) {
        let _ = read_gltf(&text[..cut], &|_| None);
    }

    // Wraparound byteOffset and huge bufferView-less count must error cleanly without panic/OOM.
    let wrap = r#"{
        "buffers":[{"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAA","byteLength":12}],
        "bufferViews":[{"buffer":0,"byteOffset":18446744073709551612,"byteLength":12}],
        "accessors":[{"bufferView":0,"byteOffset":4,"componentType":5126,"count":1,"type":"VEC3"}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],
        "nodes":[{"mesh":0}],
        "scenes":[{"nodes":[0]}]
    }"#;
    assert!(read_gltf(wrap, &|_| None).is_err());

    let huge_zeros = r#"{
        "accessors":[{"componentType":5126,"count":900000000,"type":"VEC3"}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],
        "nodes":[{"mesh":0}],
        "scenes":[{"nodes":[0]}]
    }"#;
    assert!(read_gltf(huge_zeros, &|_| None).is_err());
}
