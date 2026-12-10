//! Identifiers used inside an assembly.

use serde::{Deserialize, Serialize};

macro_rules! id_type {
    ($(#[$m:meta])* $name:ident) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub struct $name(pub u64);
    };
}

id_type!(/// Instance of a part or sub-assembly.
    InstanceId);
id_type!(/// Mate between two connectors.
    MateId);
id_type!(/// Mate connector (local frame on an instance).
    ConnectorId);
id_type!(/// Rigid group of instances.
    GroupId);
id_type!(/// Mate relation (gear, rack & pinion, screw).
    RelationId);

/// Opaque reference to what an instance shows. The assembly never interprets it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PartRef {
    /// A part/body of a part studio (e.g. `"studio-3/body-7"`).
    Part(String),
    /// Another assembly document used as a sub-assembly.
    SubAssembly(String),
}
