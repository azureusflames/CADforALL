//! Public output types of the drawing editor.

use cad_drawing::{Drawing, SourceBody};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DrawingExportFormat {
    Svg,
    Dxf,
    Pdf,
}

impl DrawingExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Svg => "svg",
            Self::Dxf => "dxf",
            Self::Pdf => "pdf",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Svg => "SVG",
            Self::Dxf => "DXF (R12)",
            Self::Pdf => "PDF",
        }
    }
}

/// What the editor asks the host to do.
#[derive(Clone, Debug, PartialEq)]
pub enum DrawingEvent {
    /// The drawing was modified: record an undo step and store it in the document.
    Changed,
    /// The user asked to export: show a save dialog, then call [`export_bytes`].
    Export(DrawingExportFormat),
    /// Text for the status bar.
    Status(String),
}

/// Render the drawing in the requested format (the host writes the bytes).
pub fn export_bytes(drawing: &Drawing, sources: &[SourceBody], fmt: DrawingExportFormat) -> Result<Vec<u8>, String> {
    let r = match fmt {
        DrawingExportFormat::Svg => drawing.to_svg(sources).map(String::into_bytes),
        DrawingExportFormat::Dxf => drawing.to_dxf(sources).map(String::into_bytes),
        DrawingExportFormat::Pdf => drawing.to_pdf(sources),
    };
    r.map_err(|e| e.to_string())
}
