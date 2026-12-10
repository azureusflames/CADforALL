use super::*;
use crate::test_util::*;
use cad_core::{DMat4, DVec3};
use std::io::Read;

#[test]
fn zip_structure() {
    let data = write(&two_boxes()).unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(&data)).unwrap();
    let names: Vec<String> = z.file_names().map(|n| n.unwrap().to_string()).collect();
    for n in ["[Content_Types].xml", "_rels/.rels", "3D/3dmodel.model"] {
        assert!(names.iter().any(|x| x == n), "missing {n}");
    }
    let mut s = String::new();
    z.by_name("3D/3dmodel.model").unwrap().read_to_string(&mut s).unwrap();
    assert!(s.contains("unit=\"millimeter\""));
    assert!(s.contains("<basematerials id=\"1\">"));
    assert!(s.contains("displaycolor=\"#FF0000FF\""));
}

#[test]
fn roundtrip_with_transform_and_colors() {
    let mut bodies = two_boxes();
    bodies[1].transform = DMat4::from_translation(DVec3::new(0.0, 100.0, 0.0)) * DMat4::from_rotation_z(0.5);
    let r = read(&write(&bodies).unwrap()).unwrap();
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].name, "a");
    assert_eq!(r[0].color, Some([1.0, 0.0, 0.0, 1.0]));
    assert!((r[1].transform.to_cols_array().iter().zip(bodies[1].transform.to_cols_array()).all(|(a, b)| (a - b).abs() < 1e-9)));
    assert_close(volume(&r[1].world_mesh()), 125.0, 1e-9);
    assert!(is_watertight(&r[0].mesh));
}

#[test]
fn units_and_components() {
    let xml = r#"<?xml version="1.0"?><model unit="inch" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources>
<object id="1" type="model"><mesh><vertices><vertex x="0" y="0" z="0"/><vertex x="1" y="0" z="0"/><vertex x="0" y="1" z="0"/><vertex x="0" y="0" z="1"/></vertices>
<triangles><triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/><triangle v1="0" v2="3" v3="2"/><triangle v1="1" v2="2" v3="3"/></triangles></mesh></object>
<object id="2" type="model"><components><component objectid="1" transform="1 0 0 0 1 0 0 0 1 2 0 0"/></components></object>
</resources><build><item objectid="2"/></build></model>"#;
    let mut zw = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    use std::io::Write;
    zw.start_file("3D/3dmodel.model", zip::write::SimpleFileOptions::default()).unwrap();
    zw.write_all(xml.as_bytes()).unwrap();
    let data = zw.finish().unwrap().into_inner();
    let r = read(&data).unwrap();
    assert_eq!(r.len(), 1);
    let w = r[0].world_mesh();
    assert_close(volume(&w), 25.4f64.powi(3) / 6.0, 1e-9);
    assert_close(bbox(&w).0.x, 2.0 * 25.4, 1e-9);
}

#[test]
fn malformed_never_panics() {
    let data = write(&two_boxes()).unwrap();
    for cut in (0..data.len()).step_by(97) {
        let _ = read(&data[..cut]);
    }
    assert!(read(b"not a zip").is_err());
}
