use super::*;
use crate::test_util::*;

#[test]
fn binary_roundtrip() {
    let bodies = two_boxes();
    let data = write_binary(&bodies);
    assert!(is_binary(&data));
    let r = read(&data).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].mesh.triangles.len(), 24);
    assert_eq!(r[0].mesh.positions.len(), 16); // welded
    assert_close(volume(&r[0].mesh), 6000.0 + 125.0, 1e-6);
}

#[test]
fn ascii_roundtrip_multi_solid() {
    let bodies = two_boxes();
    let text = write_ascii(&bodies);
    let r = read(text.as_bytes()).unwrap();
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].name, "a");
    assert!(is_watertight(&r[0].mesh));
    assert_close(volume(&r[1].mesh), 125.0, 1e-6);
    let (lo, hi) = bbox(&r[1].mesh);
    assert_close(lo.x, 20.0, 1e-9);
    assert_close(hi.x, 25.0, 1e-9);
}

#[test]
fn malformed_never_panics() {
    let data = write_binary(&two_boxes());
    for cut in [0, 10, 83, 84, 100, 133, data.len() - 1] {
        let _ = read(&data[..cut]);
    }
    let text = write_ascii(&two_boxes());
    for cut in (0..text.len()).step_by(37) {
        let _ = read(&text.as_bytes()[..cut]);
    }
    assert!(read(b"solid x\n vertex 1 2\n").is_err());
}

#[test]
fn bom_ascii_and_padded_solid_header_binary_detected() {
    let ascii = format!("\u{feff}{}", write_ascii(&two_boxes()));
    let r_ascii = read(ascii.as_bytes()).unwrap();
    assert_eq!(r_ascii.len(), 2);
    assert_close(volume(&r_ascii[0].mesh), 6000.0, 1e-6);

    let mut bin = write_binary(&two_boxes());
    bin[..11].copy_from_slice(b"solid trick");
    bin.extend_from_slice(b"\r\n"); // trailing padding so 84 + 50*n != len
    assert!(!is_binary(&bin));
    let r_bin = read(&bin).unwrap();
    assert_eq!(r_bin.len(), 1);
    assert_eq!(r_bin[0].mesh.triangles.len(), 24);
}
