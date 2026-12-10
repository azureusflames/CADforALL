//! Every user-invokable command.

use crate::icons::Icon;
use serde::{Deserialize, Serialize};

/// Where an action's shortcut is active (shortcuts may be reused across
/// non-overlapping contexts, e.g. a sketch tool and a part feature).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionContext {
    Global,
    Modeling,
    Sketch,
}

impl ActionContext {
    pub fn overlaps(self, o: ActionContext) -> bool {
        self == ActionContext::Global || o == ActionContext::Global || self == o
    }
}

macro_rules! actions {
    ($( $cat:literal { $( $v:ident => $label:literal, $icon:ident, $ctx:ident, [$($chord:literal),*] ; )* } )*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum Action { $($($v,)*)* }

        impl Action {
            pub const ALL: &'static [Action] = &[$($(Action::$v,)*)*];

            pub fn label(self) -> &'static str {
                match self { $($(Action::$v => $label,)*)* }
            }
            pub fn category(self) -> &'static str {
                match self { $($(Action::$v => $cat,)*)* }
            }
            pub fn icon(self) -> Icon {
                match self { $($(Action::$v => Icon::$icon,)*)* }
            }
            pub fn context(self) -> ActionContext {
                match self { $($(Action::$v => ActionContext::$ctx,)*)* }
            }
            /// Default shortcut strings (parsed by `KeyChord::parse`).
            pub fn default_chords(self) -> &'static [&'static str] {
                match self { $($(Action::$v => &[$($chord),*],)*)* }
            }
            /// Stable identifier used in settings files.
            pub fn id(self) -> &'static str {
                match self { $($(Action::$v => stringify!($v),)*)* }
            }
        }
    };
}

actions! {
    "File" {
        NewDocument => "New document", New, Global, ["Ctrl+N"];
        Open => "Open…", Open, Global, ["Ctrl+O"];
        Save => "Save", Save, Global, ["Ctrl+S"];
        SaveAs => "Save as…", SaveAs, Global, ["Ctrl+Shift+S"];
        Import => "Import…", Import, Global, ["Ctrl+I"];
        Export => "Export…", Export, Global, ["Ctrl+E"];
        CloseDocument => "Close document", Close, Global, ["Ctrl+W"];
        Quit => "Quit", Quit, Global, ["Ctrl+Q"];
    }
    "Edit" {
        Undo => "Undo", Undo, Global, ["Ctrl+Z"];
        Redo => "Redo", Redo, Global, ["Ctrl+Y", "Ctrl+Shift+Z"];
        Delete => "Delete", Delete, Global, ["Delete"];
        SelectAll => "Select all", Select, Global, ["Ctrl+A"];
        ClearSelection => "Clear selection", Select, Global, ["Space"];
        Rename => "Rename", Rename, Global, ["F2"];
        Escape => "Cancel / escape", Close, Global, ["Escape"];
        Confirm => "Accept dialog", Check, Global, ["Enter"];
    }
    "View" {
        ViewFront => "Front", ViewFront, Global, ["Shift+1"];
        ViewBack => "Back", ViewBack, Global, ["Shift+2"];
        ViewLeft => "Left", ViewLeft, Global, ["Shift+3"];
        ViewRight => "Right", ViewRight, Global, ["Shift+4"];
        ViewTop => "Top", ViewTop, Global, ["Shift+5"];
        ViewBottom => "Bottom", ViewBottom, Global, ["Shift+6"];
        ViewIso => "Isometric", ViewIso, Global, ["Shift+7"];
        NormalTo => "Normal to selection", NormalTo, Global, ["N"];
        ZoomFit => "Zoom to fit", ZoomFit, Global, ["F"];
        ZoomIn => "Zoom in", ZoomIn, Global, ["Ctrl+Plus"];
        ZoomOut => "Zoom out", ZoomOut, Global, ["Ctrl+Minus"];
        ToggleProjection => "Perspective / orthographic", Projection, Global, ["Shift+P"];
        ToggleGrid => "Show grid", Grid, Global, ["Alt+G"];
        TogglePlanes => "Show planes", Plane, Global, [];
        ToggleEdges => "Show edges", Edge, Global, [];
        ToggleFeatureTree => "Feature tree", Tree, Global, ["Ctrl+1"];
        ToggleProperties => "Properties", Properties, Global, ["Ctrl+2"];
        ToggleErrorLog => "Log", Log, Global, ["Ctrl+3"];
        ToggleVariables => "Variables", Dimension, Global, ["Ctrl+4"];
        ToggleToolbar => "Toolbar", Toolbar, Global, [];
        ToggleStatusBar => "Status bar", StatusBar, Global, [];
        ToggleDocTabs => "Document tabs", Tabs, Global, [];
        ResetLayout => "Reset layout", Layout, Global, [];
        SectionView => "Section view", SectionView, Global, ["Alt+X"];
    }
    "Insert" {
        NewPartStudio => "New Part Studio", PartStudio, Global, [];
        NewAssembly => "New Assembly", Assembly, Global, [];
        NewDrawing => "New Drawing", Drawing, Global, [];
    }
    "Sketch" {
        NewSketch => "Sketch", Sketch, Modeling, ["Shift+S"];
        FinishSketch => "Finish sketch", Check, Sketch, ["Ctrl+Enter"];
        SketchLine => "Line", Line, Sketch, ["L"];
        SketchRectangle => "Rectangle", Rectangle, Sketch, ["G"];
        SketchCenterRectangle => "Center rectangle", CenterRectangle, Sketch, ["Shift+G"];
        SketchCircle => "Circle", Circle, Sketch, ["C"];
        SketchArc => "3-point arc", Arc, Sketch, ["A"];
        SketchTangentArc => "Tangent arc", TangentArc, Sketch, ["Shift+A"];
        SketchSpline => "Spline", Spline, Sketch, ["S"];
        SketchPoint => "Point", Point, Sketch, ["P"];
        SketchSlot => "Slot", Slot, Sketch, [];
        SketchPolygon => "Polygon", Polygon, Sketch, [];
        SketchText => "Text", Text, Sketch, [];
        SketchImage => "Image underlay", Image, Sketch, [];
        SketchConstruction => "Construction", Construction, Sketch, ["Q"];
        SketchTrim => "Trim", Trim, Sketch, ["T"];
        SketchExtend => "Extend", Extend, Sketch, [];
        SketchOffset => "Offset", Offset, Sketch, ["O"];
        SketchMirror => "Mirror", Mirror, Sketch, [];
        SketchFillet => "Sketch fillet", Fillet, Sketch, ["Shift+F"];
        SketchUseEdges => "Use (project)", Project, Sketch, ["U"];
        Dimension => "Dimension", Dimension, Sketch, ["D"];
        SketchCenterPointArc => "Center-point arc", Arc, Sketch, [];
        SketchCircle3Point => "3-point circle", Circle, Sketch, [];
        SketchEllipse => "Ellipse", Circle, Sketch, [];
        SketchSplit => "Split", Split, Sketch, [];
        SketchChamfer => "Sketch chamfer", Chamfer, Sketch, [];
        SketchLinearPattern => "Linear sketch pattern", LinearPattern, Sketch, [];
        SketchCircularPattern => "Circular sketch pattern", CircularPattern, Sketch, [];
        SketchSelect => "Select", Cursor, Sketch, [];
    }
    "Constraints" {
        ConstrainCoincident => "Coincident", Coincident, Sketch, ["I"];
        ConstrainHorizontal => "Horizontal", Horizontal, Sketch, ["H"];
        ConstrainVertical => "Vertical", Vertical, Sketch, ["V"];
        ConstrainParallel => "Parallel", Parallel, Sketch, [];
        ConstrainPerpendicular => "Perpendicular", Perpendicular, Sketch, [];
        ConstrainTangent => "Tangent", Tangent, Sketch, [];
        ConstrainEqual => "Equal", Equal, Sketch, ["E"];
        ConstrainMidpoint => "Midpoint", Midpoint, Sketch, ["M"];
        ConstrainConcentric => "Concentric", Concentric, Sketch, [];
        ConstrainSymmetric => "Symmetric", Symmetric, Sketch, [];
        ConstrainFix => "Fix", Fix, Sketch, ["X"];
        ConstrainCollinear => "Collinear", Parallel, Sketch, [];
        ConstrainNormal => "Normal", Perpendicular, Sketch, [];
        ConstrainPointOnCurve => "Point on curve", Coincident, Sketch, [];
    }
    "Features" {
        Extrude => "Extrude", Extrude, Modeling, ["Shift+E"];
        Revolve => "Revolve", Revolve, Modeling, ["Shift+W"];
        Sweep => "Sweep", Sweep, Modeling, [];
        Loft => "Loft", Loft, Modeling, [];
        Fillet => "Fillet", Fillet, Modeling, ["Shift+F"];
        Chamfer => "Chamfer", Chamfer, Modeling, ["Shift+C"];
        Shell => "Shell", Shell, Modeling, [];
        Hole => "Hole", Hole, Modeling, ["Shift+H"];
        Draft => "Draft", Draft, Modeling, [];
        OffsetFace => "Offset face", Shell, Modeling, [];
        MoveFace => "Move face", Cursor, Modeling, [];
        DeleteFace => "Delete face", Delete, Modeling, [];
        ReplaceFace => "Replace face", Plane, Modeling, [];
        LinearPattern => "Linear pattern", LinearPattern, Modeling, [];
        CircularPattern => "Circular pattern", CircularPattern, Modeling, [];
        MirrorFeature => "Mirror", Mirror, Modeling, [];
        BooleanFeature => "Boolean", Boolean, Modeling, [];
        SplitPart => "Split", Split, Modeling, [];
        PlaneFeature => "Plane", Plane, Modeling, [];
        AxisFeature => "Axis", Edge, Modeling, [];
        TransformFeature => "Transform", Cursor, Modeling, [];
        DeleteBodies => "Delete parts", Delete, Modeling, [];
        Primitive => "Primitive solid", Body, Modeling, [];
        Gear => "Gear", Gear, Modeling, [];
        Thread => "Thread", Thread, Modeling, [];
        StandardPart => "Standard part", StandardPart, Modeling, [];
        Fit => "Fit", Fit, Modeling, [];
    }
    "Assembly" {
        AsmInsert => "Insert parts", Import, Global, [];
        AsmMate => "Mate", Coincident, Global, [];
        AsmMateFastened => "Fastened mate", Fix, Global, [];
        AsmMateRevolute => "Revolute mate", Revolve, Global, [];
        AsmMateSlider => "Slider mate", Extend, Global, [];
        AsmMateCylindrical => "Cylindrical mate", Concentric, Global, [];
        AsmMatePlanar => "Planar mate", Plane, Global, [];
        AsmMateBall => "Ball mate", Circle, Global, [];
        AsmMatePinSlot => "Pin slot mate", Slot, Global, [];
        AsmMateParallel => "Parallel mate", Parallel, Global, [];
        AsmMateTangent => "Tangent mate", Tangent, Global, [];
        AsmTransform => "Transform instance", Cursor, Global, [];
        AsmToggleFixed => "Fix / unfix instance", Fix, Global, [];
        AsmToggleHidden => "Hide / show instance", Eye, Global, [];
        AsmToggleSuppressed => "Suppress / unsuppress instance", Suppressed, Global, [];
        AsmLinearPattern => "Linear instance pattern", LinearPattern, Global, [];
        AsmCircularPattern => "Circular instance pattern", CircularPattern, Global, [];
        AsmGroup => "Group instances", Folder, Global, [];
        AsmAnimate => "Animate mate", Revolve, Global, [];
        AsmInterference => "Check interference", Boolean, Global, [];
        AsmBom => "Bill of materials", Tree, Global, [];
        AsmExplode => "Exploded view", Split, Global, [];
        AsmSolve => "Solve mates", Check, Global, [];
    }
    "Drawing" {
        DrwBaseView => "Base view", ViewIso, Global, [];
        DrwProjectedView => "Projected view", ViewFront, Global, [];
        DrwSectionView => "Section view", Split, Global, [];
        DrwDetailView => "Detail view", ZoomIn, Global, [];
        DrwDimLinear => "Aligned dimension", Dimension, Global, [];
        DrwDimHorizontal => "Horizontal dimension", Horizontal, Global, [];
        DrwDimVertical => "Vertical dimension", Vertical, Global, [];
        DrwDimRadius => "Radius dimension", Arc, Global, [];
        DrwDimDiameter => "Diameter dimension", Circle, Global, [];
        DrwDimAngle => "Angle dimension", Perpendicular, Global, [];
        DrwNote => "Note", Rename, Global, [];
        DrwCenterMark => "Center mark", Origin, Global, [];
        DrwCenterline => "Centerline", Construction, Global, [];
        DrwToggleHidden => "Show hidden lines", Edge, Global, [];
        DrwExportSvg => "Export drawing as SVG", Export, Global, [];
        DrwExportDxf => "Export drawing as DXF", Export, Global, [];
        DrwExportPdf => "Export drawing as PDF", Export, Global, [];
    }
    "Tools" {
        Measure => "Measure", Measure, Global, ["Shift+M"];
        MassProperties => "Mass properties", Mass, Global, [];
        PrintCheck => "Analyze for printing", PrintCheck, Global, [];
        ModelResolution => "Model resolution…", Settings, Global, [];
        Settings => "Settings…", Settings, Global, ["Ctrl+Comma"];
        About => "About CADforALL", Info, Global, ["F1"];
    }
}

impl Action {
    /// Categories in declaration order.
    pub fn categories() -> Vec<&'static str> {
        let mut v: Vec<&'static str> = Vec::new();
        for a in Self::ALL {
            if !v.contains(&a.category()) {
                v.push(a.category());
            }
        }
        v
    }

    pub fn from_id(id: &str) -> Option<Action> {
        Self::ALL.iter().copied().find(|a| a.id() == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_roundtrip_and_unique() {
        let mut seen = std::collections::HashSet::new();
        for a in Action::ALL {
            assert!(seen.insert(a.id()));
            assert_eq!(Action::from_id(a.id()), Some(*a));
        }
    }
}
