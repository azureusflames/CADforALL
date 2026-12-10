//! Standard parts in assemblies: each distinct part (kind, size, length,
//! thread, detail) lives once as a `StandardPart` feature (op New, Top
//! plane, at the origin) in a part studio named [`LIBRARY_STUDIO`]; an
//! assembly instance references that body and gets a mate connector on the
//! part's insertion frame (origin on the axis at the head underside / the
//! face the part sits on, z = the part axis pointing out of that face).
//!
//! Mating: a *fastened* mate between this connector and the connector of a
//! hole's top circular edge (z = the face normal) seats the part without
//! flipping (`flip = false`).

use crate::feature::{Feature, FeatureKind, StandardPartFeature};
use crate::ids::{FeatureId, ItemId};
use crate::refs::PlaneRef;
use crate::session::Session;
use cad_assembly::{ConnectorId, InstanceId, PartRef};
use cad_core::{DMat4, DVec3};

/// Name of the part studio holding library parts used by assemblies.
pub const LIBRARY_STUDIO: &str = "Standard parts";

/// Result of [`insert_into_assembly`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InsertedPart {
    pub studio: ItemId,
    pub feature: FeatureId,
    pub instance: InstanceId,
    pub connector: ConnectorId,
}

/// The library definition used for `p` (placement reset to the origin).
fn library_def(p: &StandardPartFeature) -> StandardPartFeature {
    StandardPartFeature {
        plane: PlaneRef::Top,
        hole: None,
        position: StandardPartFeature::default().position,
        offset: StandardPartFeature::default().offset,
        rotation: StandardPartFeature::default().rotation,
        flip: false,
        op: Default::default(),
        ..p.clone()
    }
}

/// Insert a standard part into `assembly` at `transform` (one undo step).
pub fn insert_into_assembly(s: &mut Session, assembly: ItemId, part: &StandardPartFeature, transform: DMat4) -> Result<InsertedPart, String> {
    if !s.doc.assemblies.iter().any(|a| a.id == assembly) {
        return Err(format!("no assembly with id {}", assembly.0));
    }
    let def = library_def(part);
    let spec_name = crate::regen::features::standard_part::part_spec(&crate::regen::Evaluator::new(&s.doc), &def)
        .map_err(|e| e.to_string())?
        .designation();
    let r = s.edit("Insert standard part", |doc| {
        let studio = match doc.studios.iter().find(|st| st.name == LIBRARY_STUDIO) {
            Some(st) => st.id,
            None => doc.add_studio(LIBRARY_STUDIO),
        };
        let existing = doc
            .studio(studio)
            .and_then(|st| st.features.iter().find(|f| !f.suppressed && matches!(&f.kind, FeatureKind::StandardPart(x) if *x == def)).map(|f| f.id));
        let feature = match existing {
            Some(id) => id,
            None => {
                let id = doc.alloc_feature_id();
                let st = doc.studio_mut(studio).unwrap();
                st.insert_at_rollback(Feature { id, name: spec_name.clone(), suppressed: false, kind: FeatureKind::StandardPart(def.clone()) });
                id
            }
        };
        let asm = &mut doc.assemblies.iter_mut().find(|a| a.id == assembly).unwrap().assembly;
        let n = asm.instances.iter().filter(|i| i.name.starts_with(&spec_name)).count();
        let name = format!("{spec_name} <{}>", n + 1);
        let instance = asm.add_instance(name, PartRef::Part(format!("{}/{}", studio.0, feature.0)), transform);
        let frame = cad_assembly::Frame { origin: DVec3::ZERO, z: DVec3::Z, x: DVec3::X };
        let connector = asm.add_connector(instance, frame);
        if let Some(c) = asm.mate_connectors.iter_mut().find(|c| c.id == connector) {
            c.name = "Insertion".into();
        }
        InsertedPart { studio, feature, instance, connector }
    });
    if let Some(e) = s.result(r.studio).and_then(|st| st.errors.get(&r.feature)) {
        let e = e.clone();
        s.undo();
        return Err(e);
    }
    Ok(r)
}
