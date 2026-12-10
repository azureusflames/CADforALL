//! Encoding of assembly objects into opaque scene / tree ids.
//!
//! * Instance bodies use the raw instance id (assembly ids are small).
//! * Connector triads use `TRIAD_BIT | connector id`; the hover preview triad
//!   uses [`PREVIEW_TRIAD`], the second picked connector [`PENDING_TRIAD`].
//! * Inside an instance body, edge / vertex ids are indices into the part's
//!   `DisplayMesh::edges` / `vertices`, face ids are the mesh face ids.
//! * Tree folders use `FOLDER_BIT | n`. Instances, mates and groups share the
//!   assembly's id counter so their raw ids never collide.

use cad_assembly::{ConnectorId, InstanceId};

pub const TRIAD_BIT: u64 = 1 << 62;
pub const PREVIEW_TRIAD: u64 = TRIAD_BIT | (1 << 61);
pub const PENDING_TRIAD: u64 = TRIAD_BIT | (1 << 60);
pub const FOLDER_BIT: u64 = 1 << 63;
pub const FOLDER_INSTANCES: u64 = FOLDER_BIT | 1;
pub const FOLDER_MATES: u64 = FOLDER_BIT | 2;
pub const FOLDER_GROUPS: u64 = FOLDER_BIT | 3;

pub fn instance_body(id: InstanceId) -> u64 {
    id.0
}

pub fn triad_body(id: ConnectorId) -> u64 {
    TRIAD_BIT | id.0
}

/// What a scene body id refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyKind {
    Instance(InstanceId),
    Connector(ConnectorId),
    Preview,
}

pub fn decode_body(id: u64) -> BodyKind {
    if id == PREVIEW_TRIAD || id == PENDING_TRIAD {
        BodyKind::Preview
    } else if id & TRIAD_BIT != 0 {
        BodyKind::Connector(ConnectorId(id & !TRIAD_BIT))
    } else {
        BodyKind::Instance(InstanceId(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        assert_eq!(decode_body(instance_body(InstanceId(7))), BodyKind::Instance(InstanceId(7)));
        assert_eq!(decode_body(triad_body(ConnectorId(9))), BodyKind::Connector(ConnectorId(9)));
        assert_eq!(decode_body(PREVIEW_TRIAD), BodyKind::Preview);
    }
}
