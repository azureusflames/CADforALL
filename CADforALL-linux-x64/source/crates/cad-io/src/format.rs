//! File format registry: extensions, detection, capabilities, dispatch.

use crate::{IoError, MeshBody, Result};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileFormat {
    Stl,
    Obj,
    ThreeMf,
    Gltf,
    Glb,
    Step,
    Dxf,
    Svg,
}

/// What kind of data a format carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FormatKind {
    /// Triangle meshes.
    Mesh,
    /// Exact boundary representation (imported as tessellated bodies).
    Brep,
    /// 2D curves / drawings.
    Drawing2D,
}

impl FileFormat {
    /// Rough size in bytes of a mesh export with `tris` triangles and
    /// `verts` vertices (for "estimated file size" read-outs; 2D and STEP
    /// formats return None).
    pub fn estimate_mesh_bytes(self, tris: usize, verts: usize) -> Option<u64> {
        let (t, v) = (tris as u64, verts as u64);
        Some(match self {
            Self::Stl => 84 + 50 * t,
            Self::Obj => 64 + 40 * v + 28 * t,
            // XML (~60 B per vertex, ~45 B per triangle), deflated to ~35 %.
            Self::ThreeMf => 1024 + (60 * v + 45 * t) * 35 / 100,
            // Positions + normals (render mesh with split creases ≈ 1.3 v) + u32 indices.
            Self::Glb => 512 + (v * 13 / 10) * 24 + 12 * t,
            Self::Gltf => 1024 + ((v * 13 / 10) * 24 + 12 * t) * 4 / 3,
            Self::Step | Self::Dxf | Self::Svg => return None,
        })
    }

    pub const ALL: [FileFormat; 8] = [
        Self::Step, Self::Stl, Self::ThreeMf, Self::Obj, Self::Glb, Self::Gltf, Self::Dxf, Self::Svg,
    ];

    /// Human readable name for file dialogs.
    pub fn name(self) -> &'static str {
        match self {
            Self::Stl => "STL (Stereolithography)",
            Self::Obj => "Wavefront OBJ",
            Self::ThreeMf => "3D Manufacturing Format (3MF)",
            Self::Gltf => "glTF 2.0 (JSON, embedded)",
            Self::Glb => "glTF 2.0 Binary (GLB)",
            Self::Step => "STEP (ISO 10303-21)",
            Self::Dxf => "AutoCAD DXF",
            Self::Svg => "Scalable Vector Graphics (SVG)",
        }
    }

    /// Lower-case extensions without dot; the first is the preferred one.
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Stl => &["stl"],
            Self::Obj => &["obj"],
            Self::ThreeMf => &["3mf"],
            Self::Gltf => &["gltf"],
            Self::Glb => &["glb"],
            Self::Step => &["step", "stp", "p21"],
            Self::Dxf => &["dxf"],
            Self::Svg => &["svg"],
        }
    }

    pub fn kind(self) -> FormatKind {
        match self {
            Self::Step => FormatKind::Brep,
            Self::Dxf | Self::Svg => FormatKind::Drawing2D,
            _ => FormatKind::Mesh,
        }
    }

    pub fn can_import(self) -> bool {
        !matches!(self, Self::Svg)
    }

    pub fn can_export(self) -> bool {
        true
    }

    /// True when the format can hold 3D bodies (import into a part studio).
    pub fn is_3d(self) -> bool {
        self.kind() != FormatKind::Drawing2D
    }

    pub fn from_extension(ext: &str) -> Option<FileFormat> {
        let e = ext.trim_start_matches('.').to_ascii_lowercase();
        Self::ALL.into_iter().find(|f| f.extensions().contains(&e.as_str()))
    }

    /// Detect by extension.
    pub fn detect_path(path: &Path) -> Option<FileFormat> {
        path.extension().and_then(|e| e.to_str()).and_then(Self::from_extension)
    }

    /// Detect from content (magic numbers / leading text).
    pub fn detect_bytes(data: &[u8]) -> Option<FileFormat> {
        if data.starts_with(b"PK\x03\x04") {
            return Some(Self::ThreeMf);
        }
        if data.starts_with(b"glTF") {
            return Some(Self::Glb);
        }
        if crate::stl::is_binary(data) {
            return Some(Self::Stl);
        }
        let head = String::from_utf8_lossy(&data[..data.len().min(4096)]);
        let t = head.trim_start_matches('\u{feff}').trim_start();
        if t.starts_with("ISO-10303-21") {
            return Some(Self::Step);
        }
        if t.starts_with("solid") {
            return Some(Self::Stl);
        }
        if t.starts_with('{') && t.contains("\"asset\"") {
            return Some(Self::Gltf);
        }
        if t.contains("<svg") {
            return Some(Self::Svg);
        }
        let mut lines = t.lines().map(str::trim);
        if lines.next() == Some("0") && lines.next().is_some_and(|l| l == "SECTION") {
            return Some(Self::Dxf);
        }
        if t.lines().any(|l| l.starts_with("v ")) && t.lines().any(|l| l.starts_with("f ")) {
            return Some(Self::Obj);
        }
        None
    }

    /// Detect by content first (more reliable), falling back to the extension.
    pub fn detect(path: &Path, data: &[u8]) -> Option<FileFormat> {
        let by_ext = Self::detect_path(path);
        match (Self::detect_bytes(data), by_ext) {
            (Some(Self::Glb), Some(Self::Gltf)) => Some(Self::Glb),
            (Some(b), _) => Some(b),
            (None, e) => e,
        }
    }

    /// File dialog filter list: (name, extensions) of importable 3D formats.
    pub fn import_filters() -> Vec<(&'static str, &'static [&'static str])> {
        Self::ALL.iter().filter(|f| f.can_import()).map(|f| (f.name(), f.extensions())).collect()
    }
}

/// Import any 3D format (STEP, STL, OBJ, 3MF, glTF/GLB) into bodies.
pub fn import_mesh_file(path: &Path) -> Result<Vec<MeshBody>> {
    let data = std::fs::read(path)?;
    match FileFormat::detect(path, &data).ok_or(IoError::UnknownFormat)? {
        FileFormat::Stl => crate::stl::read(&data),
        FileFormat::Obj => crate::obj::read_file(path, &Default::default()),
        FileFormat::ThreeMf => crate::threemf::read(&data),
        FileFormat::Glb => crate::gltf::read_glb(&data),
        FileFormat::Gltf => crate::gltf::read_file(path),
        FileFormat::Step => crate::step::read(&String::from_utf8_lossy(&data)),
        f => Err(IoError::Unsupported(format!("{} is not a 3D format", f.name()))),
    }
}

/// Export bodies to any 3D format chosen by the path's extension.
pub fn export_mesh_file(path: &Path, bodies: &[MeshBody]) -> Result<()> {
    match FileFormat::detect_path(path).ok_or(IoError::UnknownFormat)? {
        FileFormat::Stl => crate::stl::write_file(path, bodies, true),
        FileFormat::Obj => crate::obj::write_file(path, bodies, true),
        FileFormat::ThreeMf => crate::threemf::write_file(path, bodies),
        FileFormat::Glb | FileFormat::Gltf => crate::gltf::write_file(path, bodies),
        FileFormat::Step => crate::step::write_file(path, bodies),
        f => Err(IoError::Unsupported(format!("{} cannot hold 3D bodies", f.name()))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_and_detection() {
        assert_eq!(FileFormat::from_extension("STP"), Some(FileFormat::Step));
        assert_eq!(FileFormat::detect_path(Path::new("a/b.3mf")), Some(FileFormat::ThreeMf));
        assert_eq!(FileFormat::detect_bytes(b"ISO-10303-21;\nHEADER;"), Some(FileFormat::Step));
        assert_eq!(FileFormat::detect_bytes(b"solid x\nendsolid"), Some(FileFormat::Stl));
        assert_eq!(FileFormat::detect_bytes(b"  0\nSECTION\n  2\nENTITIES"), Some(FileFormat::Dxf));
        assert_eq!(FileFormat::detect_bytes(b"glTF\x02\0\0\0"), Some(FileFormat::Glb));
        assert_eq!(FileFormat::detect_bytes(b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n"), Some(FileFormat::Obj));
        assert_eq!(FileFormat::detect_bytes(b""), None);
        assert!(FileFormat::Step.can_import() && !FileFormat::Svg.can_import());
        assert_eq!(FileFormat::Dxf.kind(), FormatKind::Drawing2D);
    }
}
