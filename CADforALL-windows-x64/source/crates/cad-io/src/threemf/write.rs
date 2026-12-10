//! 3MF writer.

use crate::common::xml::{escape, hex_color};
use crate::{IoError, MeshBody, Result};
use cad_core::DMat4;
use std::fmt::Write as _;
use std::io::Write;
use zip::write::SimpleFileOptions;

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>
"#;

const RELS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>
"#;

/// Build the complete 3MF package.
pub fn write(bodies: &[MeshBody]) -> Result<Vec<u8>> {
    if bodies.iter().all(|b| b.mesh.triangles.is_empty()) {
        return Err(IoError::Empty);
    }
    let model = write_model_xml(bodies);
    let mut zw = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, data) in [("[Content_Types].xml", CONTENT_TYPES), ("_rels/.rels", RELS), ("3D/3dmodel.model", model.as_str())] {
        zw.start_file(name, opts)?;
        zw.write_all(data.as_bytes())?;
    }
    Ok(zw.finish()?.into_inner())
}

fn transform_attr(t: &DMat4) -> String {
    let c = t.to_cols_array();
    let v = [c[0], c[1], c[2], c[4], c[5], c[6], c[8], c[9], c[10], c[12], c[13], c[14]];
    v.iter().map(|x| format!("{}", x)).collect::<Vec<_>>().join(" ")
}

/// The `3D/3dmodel.model` XML document.
pub fn write_model_xml(bodies: &[MeshBody]) -> String {
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<model unit=\"millimeter\" xml:lang=\"en-US\" \
         xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n\
         <metadata name=\"Application\">CADforALL</metadata>\n<resources>\n",
    );
    let colored: Vec<(usize, [f32; 4])> =
        bodies.iter().enumerate().filter_map(|(i, b)| b.color.map(|c| (i, c))).collect();
    if !colored.is_empty() {
        s.push_str("<basematerials id=\"1\">\n");
        for (i, c) in &colored {
            let _ = writeln!(s, "<base name=\"{}\" displaycolor=\"{}\"/>", escape(&bodies[*i].name), hex_color(*c));
        }
        s.push_str("</basematerials>\n");
    }
    let mut items = String::new();
    let mut next_id = 2;
    for (i, b) in bodies.iter().enumerate() {
        // Mirroring transforms are baked so that winding stays outward.
        let baked;
        let (m, tf) = if b.transform.determinant() < 0.0 {
            baked = b.world_mesh();
            (&baked, DMat4::IDENTITY)
        } else {
            (&b.mesh, b.transform)
        };
        let tris: Vec<_> = m.triangles.iter().filter(|t| crate::common::body::valid_triangle(m, t)).collect();
        if tris.is_empty() {
            continue;
        }
        let id = next_id;
        next_id += 1;
        let _ = write!(s, "<object id=\"{id}\" type=\"model\" name=\"{}\"", escape(&b.name));
        if let Some(k) = colored.iter().position(|(j, _)| *j == i) {
            let _ = write!(s, " pid=\"1\" pindex=\"{k}\"");
        }
        s.push_str(">\n<mesh>\n<vertices>\n");
        for p in &m.positions {
            let _ = writeln!(s, "<vertex x=\"{}\" y=\"{}\" z=\"{}\"/>", p.x, p.y, p.z);
        }
        s.push_str("</vertices>\n<triangles>\n");
        for t in tris {
            let _ = writeln!(s, "<triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>", t[0], t[1], t[2]);
        }
        s.push_str("</triangles>\n</mesh>\n</object>\n");
        if tf == DMat4::IDENTITY {
            let _ = writeln!(items, "<item objectid=\"{id}\"/>");
        } else {
            let _ = writeln!(items, "<item objectid=\"{id}\" transform=\"{}\"/>", transform_attr(&tf));
        }
    }
    s.push_str("</resources>\n<build>\n");
    s.push_str(&items);
    s.push_str("</build>\n</model>\n");
    s
}
