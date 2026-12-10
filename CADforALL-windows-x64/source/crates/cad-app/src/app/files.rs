//! Native file dialogs (rfd) producing [`FileCommand`]s.

use crate::commands::FileCommand;

const NATIVE: (&str, &[&str]) = ("CADforALL document", &["cadfa"]);
const IMPORT: (&str, &[&str]) = ("CAD / mesh files", &["step", "stp", "stl", "obj", "3mf", "dxf", "gltf", "glb"]);
const EXPORT: (&str, &[&str]) = ("Export formats", &["step", "stp", "stl", "obj", "3mf", "dxf", "gltf", "glb", "svg", "pdf"]);

pub fn open() -> Option<FileCommand> {
    rfd::FileDialog::new().add_filter(NATIVE.0, NATIVE.1).pick_file().map(FileCommand::Open)
}

pub fn save_as() -> Option<FileCommand> {
    rfd::FileDialog::new().add_filter(NATIVE.0, NATIVE.1).set_file_name("Untitled.cadfa").save_file().map(FileCommand::SaveAs)
}

pub fn import() -> Option<FileCommand> {
    rfd::FileDialog::new().add_filter(IMPORT.0, IMPORT.1).pick_file().map(FileCommand::Import)
}

pub fn export() -> Option<FileCommand> {
    rfd::FileDialog::new().add_filter(EXPORT.0, EXPORT.1).save_file().map(FileCommand::Export)
}
