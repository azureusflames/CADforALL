//! The top-level document: variables + part studios + assemblies + drawings.

use crate::ids::{FeatureId, ItemId};
use crate::studio::PartStudio;
use cad_core::{AngleUnit, LengthUnit};
use serde::{Deserialize, Serialize};

pub const FORMAT_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DocumentUnits {
    pub length: LengthUnit,
    pub angle: AngleUnit,
}

impl Default for DocumentUnits {
    fn default() -> Self {
        DocumentUnits { length: LengthUnit::Millimeter, angle: AngleUnit::Degree }
    }
}

/// A named assembly tab.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssemblyItem {
    pub id: ItemId,
    pub name: String,
    pub assembly: cad_assembly::Assembly,
}

/// A named drawing tab.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DrawingItem {
    pub id: ItemId,
    pub name: String,
    /// The part studio whose bodies the drawing views show.
    pub source: ItemId,
    pub drawing: cad_drawing::Drawing,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Document {
    pub format_version: u32,
    pub name: String,
    #[serde(default)]
    pub units: DocumentUnits,
    pub variables: cad_expr::VariableTable,
    pub studios: Vec<PartStudio>,
    #[serde(default)]
    pub assemblies: Vec<AssemblyItem>,
    #[serde(default)]
    pub drawings: Vec<DrawingItem>,
    /// Build resolution of every solid (ADR-025). Missing in older files →
    /// Normal (their original behaviour).
    #[serde(default)]
    pub resolution: crate::resolution::ModelResolution,
    /// Next free id (shared by features, items, ...).
    pub next_id: u64,
}

impl Default for Document {
    fn default() -> Self {
        Self::new("Untitled")
    }
}

impl Document {
    pub fn new(name: impl Into<String>) -> Self {
        let mut d = Document {
            format_version: FORMAT_VERSION,
            name: name.into(),
            units: DocumentUnits::default(),
            variables: cad_expr::VariableTable::default(),
            studios: Vec::new(),
            assemblies: Vec::new(),
            drawings: Vec::new(),
            resolution: crate::resolution::ModelResolution::new_document_default(),
            next_id: 1,
        };
        let id = ItemId(d.alloc_id());
        d.studios.push(PartStudio::new(id, "Part Studio 1"));
        d
    }

    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
    pub fn alloc_feature_id(&mut self) -> FeatureId {
        FeatureId(self.alloc_id())
    }

    pub fn studio(&self, id: ItemId) -> Option<&PartStudio> {
        self.studios.iter().find(|s| s.id == id)
    }
    pub fn studio_mut(&mut self, id: ItemId) -> Option<&mut PartStudio> {
        self.studios.iter_mut().find(|s| s.id == id)
    }

    pub fn add_studio(&mut self, name: impl Into<String>) -> ItemId {
        let id = ItemId(self.alloc_id());
        self.studios.push(PartStudio::new(id, name));
        id
    }
    pub fn add_assembly(&mut self, name: impl Into<String>) -> ItemId {
        let id = ItemId(self.alloc_id());
        self.assemblies.push(AssemblyItem { id, name: name.into(), assembly: Default::default() });
        id
    }
    pub fn add_drawing(&mut self, name: impl Into<String>, source: ItemId) -> ItemId {
        let id = ItemId(self.alloc_id());
        self.drawings.push(DrawingItem { id, name: name.into(), source, drawing: Default::default() });
        id
    }
}
