//! Feature definitions. Each feature kind's parameters live in its own file.

mod axis;
mod boolean;
mod chamfer;
mod common;
mod extrude;
mod face_edit;
mod fillet;
mod fit;
mod gear;
mod hole;
mod import;
mod loft;
mod mirror;
mod pattern;
mod plane;
mod primitive;
mod revolve;
mod shell;
mod sketch;
mod split;
mod split_print;
mod standard_part;
mod sweep;
mod thread;
mod transform;

pub use axis::{AxisDef, AxisFeature};
pub use boolean::BooleanFeature;
pub use chamfer::{ChamferFeature, ChamferKind};
pub use common::{BodyOp, OpKind};
pub use extrude::{EndCondition, ExtrudeFeature};
pub use face_edit::{FaceEditFeature, FaceEditOp};
pub use fillet::{FilletFeature, RadiusPoint};
pub use fit::{FitFeature, FitPreset, FitSide, IsoFit};
pub use gear::{GearFeature, GearHub, GearSize, GearType, Hand, KeyOverride, SplineDef, SplineKind, TipReliefDef};
pub use hole::{FitClass, HoleEnd, HoleFeature, HoleLocation, HolePurpose, HoleType, ScrewHead};
pub use import::ImportFeature;
pub use loft::LoftFeature;
pub use mirror::MirrorFeature;
pub use pattern::{CircularPatternFeature, LinearPatternFeature};
pub use plane::{PlaneDef, PlaneFeature};
pub use primitive::{PrimitiveFeature, PrimitiveShape};
pub use revolve::{RevolveExtent, RevolveFeature};
pub use shell::ShellFeature;
pub use sketch::SketchFeature;
pub use split::SplitFeature;
pub use standard_part::{PartKind, StandardPartFeature, ThreadDisplay};
pub use split_print::{DowelDef, PrintCut, SplitForPrintFeature};
pub use sweep::{SweepFeature, SweepPath};
pub use thread::{ThreadFeature, ThreadLength, ThreadMode, ThreadProfile, ThreadStandard};
pub use transform::{DeleteBodiesFeature, TransformFeature};

use crate::ids::FeatureId;
use serde::{Deserialize, Serialize};

/// One entry of the feature history.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Feature {
    pub id: FeatureId,
    pub name: String,
    #[serde(default)]
    pub suppressed: bool,
    pub kind: FeatureKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FeatureKind {
    Sketch(SketchFeature),
    Plane(PlaneFeature),
    Axis(AxisFeature),
    Extrude(ExtrudeFeature),
    Revolve(RevolveFeature),
    Sweep(SweepFeature),
    Loft(LoftFeature),
    Fillet(FilletFeature),
    Chamfer(ChamferFeature),
    Shell(ShellFeature),
    Boolean(BooleanFeature),
    LinearPattern(LinearPatternFeature),
    CircularPattern(CircularPatternFeature),
    Mirror(MirrorFeature),
    Transform(TransformFeature),
    Split(SplitFeature),
    SplitForPrint(SplitForPrintFeature),
    DeleteBodies(DeleteBodiesFeature),
    Primitive(PrimitiveFeature),
    Import(ImportFeature),
    Gear(Box<GearFeature>),
    Thread(ThreadFeature),
    Hole(Box<HoleFeature>),
    StandardPart(StandardPartFeature),
    Fit(FitFeature),
    FaceEdit(FaceEditFeature),
}

impl FeatureKind {
    /// Human readable type name, also used for default feature names.
    pub fn type_name(&self) -> &'static str {
        match self {
            FeatureKind::Sketch(_) => "Sketch",
            FeatureKind::Plane(_) => "Plane",
            FeatureKind::Axis(_) => "Axis",
            FeatureKind::Extrude(_) => "Extrude",
            FeatureKind::Revolve(_) => "Revolve",
            FeatureKind::Sweep(_) => "Sweep",
            FeatureKind::Loft(_) => "Loft",
            FeatureKind::Fillet(_) => "Fillet",
            FeatureKind::Chamfer(_) => "Chamfer",
            FeatureKind::Shell(_) => "Shell",
            FeatureKind::Boolean(_) => "Boolean",
            FeatureKind::LinearPattern(_) => "Linear pattern",
            FeatureKind::CircularPattern(_) => "Circular pattern",
            FeatureKind::Mirror(_) => "Mirror",
            FeatureKind::Transform(_) => "Transform",
            FeatureKind::Split(_) => "Split",
            FeatureKind::SplitForPrint(_) => "Split for print",
            FeatureKind::DeleteBodies(_) => "Delete bodies",
            FeatureKind::Primitive(_) => "Primitive",
            FeatureKind::Import(_) => "Import",
            FeatureKind::Gear(_) => "Gear",
            FeatureKind::Thread(_) => "Thread",
            FeatureKind::Hole(_) => "Hole",
            FeatureKind::StandardPart(_) => "Standard part",
            FeatureKind::Fit(_) => "Fit",
            FeatureKind::FaceEdit(f) => f.op.type_name(),
        }
    }

    /// Features that this feature directly references (for dependency checks
    /// such as "what breaks if I delete this sketch").
    pub fn referenced_features(&self) -> Vec<FeatureId> {
        let json = serde_json::to_value(self).unwrap_or_default();
        let mut out = Vec::new();
        collect_ids(&json, &mut out);
        out.sort();
        out.dedup();
        out
    }
}

/// Walk a serialized feature and collect `sketch` / `Feature` / `body` ids.
fn collect_ids(v: &serde_json::Value, out: &mut Vec<FeatureId>) {
    let to_feature = |k: &str, n: u64| -> FeatureId {
        if matches!(k, "body" | "bodies" | "targets" | "tools") {
            FeatureId(n & 0x0000_FFFF_FFFF_FFFF)
        } else {
            FeatureId(n)
        }
    };
    match v {
        serde_json::Value::Object(m) => {
            for (k, val) in m {
                if matches!(k.as_str(), "sketch" | "Feature" | "body" | "bodies" | "targets" | "tools") {
                    if let Some(n) = val.as_u64() {
                        out.push(to_feature(k, n));
                    } else if let Some(arr) = val.as_array() {
                        for a in arr {
                            if let Some(n) = a.as_u64() {
                                out.push(to_feature(k, n));
                            }
                        }
                    }
                }
                collect_ids(val, out);
            }
        }
        serde_json::Value::Array(a) => a.iter().for_each(|x| collect_ids(x, out)),
        _ => {}
    }
}
