use super::*;
use crate::test_util::*;
use cad_core::DVec3;
use std::f64::consts::PI;

const BOX_HOLE: &str = include_str!("fixtures/box_hole.step");
const BSPLINE_PATCH: &str = include_str!("fixtures/bspline_patch.step");
const HEMISPHERE: &str = include_str!("fixtures/hemisphere.step");

fn area(m: &cad_mesh::Mesh) -> f64 {
    m.triangles.iter().map(|t| {
        let [a, b, c] = t.map(|i| m.positions[i as usize]);
        (b - a).cross(c - a).length() * 0.5
    }).sum()
}

#[test]
fn box_with_cylindrical_hole_is_watertight_with_exact_volume() {
    let r = read(BOX_HOLE).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].name, "BoxHole");
    let m = &r[0].mesh;
    assert!(is_watertight(m), "mesh must be watertight");
    let exact = 40.0 * 40.0 * 20.0 - PI * 25.0 * 20.0;
    assert_close(volume(m), exact, 0.01);
    let mut ids = m.face_ids.clone();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 7, "one face id per B-rep face");
    let (lo, hi) = bbox(m);
    assert!((lo - DVec3::ZERO).length() < 1e-9 && (hi - DVec3::new(40.0, 40.0, 20.0)).length() < 1e-9);
    // all hole vertices lie on the cylinder
    for (i, t) in m.triangles.iter().enumerate() {
        if m.face_ids[i] == 6 {
            for &v in t {
                let p = m.positions[v as usize];
                assert!(((p.x - 20.0).hypot(p.y - 20.0) - 5.0).abs() < 1e-6);
            }
        }
    }
}

#[test]
fn cylinder_bounded_by_two_circles_without_seam() {
    let two = BOX_HOLE.replace(
        "#207=ADVANCED_FACE('',(#205),#206,.F.);",
        "#208=ORIENTED_EDGE('',*,*,#113,.F.);#209=EDGE_LOOP('',(#208));#210=FACE_BOUND('',#209,.T.);\
         #211=ORIENTED_EDGE('',*,*,#114,.T.);#212=EDGE_LOOP('',(#211));#213=FACE_BOUND('',#212,.T.);\
         #207=ADVANCED_FACE('',(#210,#213),#206,.F.);",
    );
    let r = read(&two).unwrap();
    assert!(is_watertight(&r[0].mesh));
    assert_close(volume(&r[0].mesh), 32000.0 - PI * 25.0 * 20.0, 0.01);
}

#[test]
fn inch_units_are_converted() {
    let inch = BOX_HOLE.replace(
        "#10=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));",
        "#10=(CONVERSION_BASED_UNIT('INCH',#15)LENGTH_UNIT()NAMED_UNIT(#16));#15=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),#17);\
         #16=DIMENSIONAL_EXPONENTS(1.,0.,0.,0.,0.,0.,0.);#17=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));",
    );
    let r = read(&inch).unwrap();
    let (_, hi) = bbox(&r[0].mesh);
    assert_close(hi.x, 40.0 * 25.4, 1e-9);
    assert_close(volume(&r[0].mesh), (32000.0 - PI * 25.0 * 20.0) * 25.4f64.powi(3), 0.01);
}

#[test]
fn rational_bspline_surface_face() {
    let r = read(BSPLINE_PATCH).unwrap();
    let m = &r[0].mesh;
    assert!(m.triangles.len() > 10);
    assert_close(area(m), PI / 2.0 * 10.0 * 10.0, 0.01);
    for p in &m.positions {
        assert!((p.x.hypot(p.y) - 10.0).abs() < 0.05, "point off the quarter cylinder: {p:?}");
        assert!(p.z > -1e-9 && p.z < 10.0 + 1e-9);
    }
}

#[test]
fn hemisphere_pole_closure() {
    let r = read(HEMISPHERE).unwrap();
    let m = &r[0].mesh;
    assert!(is_watertight(m));
    assert_close(volume(m), 2.0 / 3.0 * PI * 1000.0, 0.01);
    assert_eq!(r[0].color, Some([0.0, 0.0, 1.0, 1.0]));
}

#[test]
fn export_import_roundtrip_with_color() {
    use crate::step::export::{write, StepWriteOptions};
    let plate = crate::MeshBody::new("plate", crate::step::export::tests::ring_plate()).with_color([1.0, 0.0, 0.0, 1.0]);
    let text = write(std::slice::from_ref(&plate), &StepWriteOptions::default()).unwrap();
    let r = read(&text).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].name, "plate");
    assert_eq!(r[0].color, Some([1.0, 0.0, 0.0, 1.0]));
    assert!(is_watertight(&r[0].mesh));
    assert_close(volume(&r[0].mesh), volume(&plate.mesh), 1e-9);
    let mut ids = r[0].mesh.face_ids.clone();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 10);
}

#[test]
fn assembly_instances_get_transforms() {
    use crate::step::export::{write, StepWriteOptions};
    let part = crate::MeshBody::new("part", box_mesh(DVec3::ZERO, DVec3::splat(10.0)));
    let text = write(&[part], &StepWriteOptions::default()).unwrap();
    let f = crate::step::parser::parse(&text).unwrap();
    let id = |k: &str| f.of_kind(k)[0].id;
    let (absr, pd, ctx, pctx, pdctx) = (
        id("ADVANCED_BREP_SHAPE_REPRESENTATION"), id("PRODUCT_DEFINITION"),
        id("GEOMETRIC_REPRESENTATION_CONTEXT"), id("PRODUCT_CONTEXT"), id("PRODUCT_DEFINITION_CONTEXT"),
    );
    let part_axis = f.get(absr).unwrap().arg(1).unwrap().as_list().unwrap()[0].as_ref_id().unwrap();
    let asm = format!(
        "#9000=PRODUCT('asm','asm','',(#{pctx}));#9001=PRODUCT_DEFINITION_FORMATION('','',#9000);\
#9002=PRODUCT_DEFINITION('design','',#9001,#{pdctx});#9003=PRODUCT_DEFINITION_SHAPE('','',#9002);\
#9010=CARTESIAN_POINT('',(0.,0.,0.));#9011=CARTESIAN_POINT('',(100.,0.,0.));#9012=DIRECTION('',(0.,0.,1.));#9013=DIRECTION('',(1.,0.,0.));\
#9014=AXIS2_PLACEMENT_3D('',#9010,#9012,#9013);#9015=AXIS2_PLACEMENT_3D('',#9011,#9012,#9013);\
#9004=SHAPE_REPRESENTATION('asm',(#9014,#9015),#{ctx});#9005=SHAPE_DEFINITION_REPRESENTATION(#9003,#9004);\
#9020=NEXT_ASSEMBLY_USAGE_OCCURRENCE('1','i1','',#9002,#{pd},$);#9021=PRODUCT_DEFINITION_SHAPE('','',#9020);\
#9022=ITEM_DEFINED_TRANSFORMATION('','',#{part_axis},#9014);\
#9023=(REPRESENTATION_RELATIONSHIP('','',#{absr},#9004)REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#9022)SHAPE_REPRESENTATION_RELATIONSHIP());\
#9024=CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#9023,#9021);\
#9030=NEXT_ASSEMBLY_USAGE_OCCURRENCE('2','i2','',#9002,#{pd},$);#9031=PRODUCT_DEFINITION_SHAPE('','',#9030);\
#9032=ITEM_DEFINED_TRANSFORMATION('','',#{part_axis},#9015);\
#9033=(REPRESENTATION_RELATIONSHIP('','',#{absr},#9004)REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#9032)SHAPE_REPRESENTATION_RELATIONSHIP());\
#9034=CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#9033,#9031);\nENDSEC;"
    );
    let text = text.replacen("ENDSEC;\nEND-ISO", &format!("{asm}\nEND-ISO"), 1);
    let r = read(&text).unwrap();
    assert_eq!(r.len(), 2);
    let mut xs: Vec<f64> = r.iter().map(|b| bbox(&b.world_mesh()).0.x).collect();
    xs.sort_by(f64::total_cmp);
    assert_close(xs[0], 0.0 + 1e-12, 1.0);
    assert_close(xs[1], 100.0, 1e-9);
    assert_eq!(r[0].name, "part");
}

#[test]
fn malformed_never_panics() {
    for cut in (0..BOX_HOLE.len()).step_by(53) {
        let _ = read(&BOX_HOLE[..cut]);
    }
    assert!(read("ISO-10303-21;DATA;ENDSEC;").is_err());
}

/// Solid of revolution about Z with caps of radius r0 (z=0) and r1 (z=h);
/// `side` is the entity text of the lateral surface with id #50.
fn capped(side: &str, r0: f64, r1: f64, h: f64) -> String {
    format!("ISO-10303-21;HEADER;ENDSEC;DATA;
#1=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));#2=(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.));
#3=(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNIT_ASSIGNED_CONTEXT((#1,#2))REPRESENTATION_CONTEXT('',''));
#10=CARTESIAN_POINT('',(0.,0.,0.));#11=CARTESIAN_POINT('',(0.,0.,{h}));#12=DIRECTION('',(0.,0.,1.));#13=DIRECTION('',(1.,0.,0.));
#14=AXIS2_PLACEMENT_3D('',#10,#12,#13);#15=AXIS2_PLACEMENT_3D('',#11,#12,#13);
#16=CIRCLE('',#14,{r0});#17=CIRCLE('',#15,{r1});
#18=CARTESIAN_POINT('',({r0},0.,0.));#19=CARTESIAN_POINT('',({r1},0.,{h}));#20=VERTEX_POINT('',#18);#21=VERTEX_POINT('',#19);
#22=EDGE_CURVE('',#20,#20,#16,.T.);#23=EDGE_CURVE('',#21,#21,#17,.T.);
#30=ORIENTED_EDGE('',*,*,#22,.F.);#31=EDGE_LOOP('',(#30));#32=FACE_OUTER_BOUND('',#31,.T.);#33=PLANE('',#14);#34=ADVANCED_FACE('',(#32),#33,.F.);
#35=ORIENTED_EDGE('',*,*,#23,.T.);#36=EDGE_LOOP('',(#35));#37=FACE_OUTER_BOUND('',#36,.T.);#38=PLANE('',#15);#39=ADVANCED_FACE('',(#37),#38,.T.);
#40=ORIENTED_EDGE('',*,*,#22,.T.);#41=EDGE_LOOP('',(#40));#42=FACE_BOUND('',#41,.T.);
#43=ORIENTED_EDGE('',*,*,#23,.F.);#44=EDGE_LOOP('',(#43));#45=FACE_BOUND('',#44,.T.);
{side}
#51=ADVANCED_FACE('',(#42,#45),#50,.T.);
#60=CLOSED_SHELL('',(#34,#39,#51));#61=MANIFOLD_SOLID_BREP('s',#60);#62=ADVANCED_BREP_SHAPE_REPRESENTATION('',(#61),#3);
ENDSEC;END-ISO-10303-21;")
}

fn frustum_volume(r0: f64, r1: f64, h: f64) -> f64 {
    PI * h / 3.0 * (r0 * r0 + r0 * r1 + r1 * r1)
}

#[test]
fn cone_extrusion_revolution_surfaces() {
    let cases = [
        // cone: semi-angle atan((r1-r0)/h) = atan(-0.25) for r0=5, r1=2.5, h=10
        (capped("#50=CONICAL_SURFACE('',#14,5.,-0.24497866312686414);", 5.0, 2.5, 10.0), frustum_volume(5.0, 2.5, 10.0)),
        (capped("#52=VECTOR('',#12,1.);#50=SURFACE_OF_LINEAR_EXTRUSION('',#16,#52);", 5.0, 5.0, 10.0), frustum_volume(5.0, 5.0, 10.0)),
        (capped("#52=DIRECTION('',(-0.25,0.,1.));#53=VECTOR('',#52,1.);#54=LINE('',#18,#53);#55=AXIS1_PLACEMENT('',#10,#12);\
                 #50=SURFACE_OF_REVOLUTION('',#54,#55);", 5.0, 2.5, 10.0), frustum_volume(5.0, 2.5, 10.0)),
    ];
    for (i, (text, exact)) in cases.iter().enumerate() {
        let r = read(text).unwrap_or_else(|e| panic!("case {i}: {e}"));
        assert!(is_watertight(&r[0].mesh), "case {i} not watertight");
        assert_close(volume(&r[0].mesh), *exact, 0.01);
    }
}

#[test]
fn full_torus_face_without_bounds() {
    let text = "ISO-10303-21;HEADER;ENDSEC;DATA;#10=CARTESIAN_POINT('',(0.,0.,0.));#12=DIRECTION('',(0.,0.,1.));#13=DIRECTION('',(1.,0.,0.));\
#14=AXIS2_PLACEMENT_3D('',#10,#12,#13);#50=TOROIDAL_SURFACE('',#14,10.,3.);#51=ADVANCED_FACE('',(),#50,.T.);\
#60=CLOSED_SHELL('',(#51));#61=MANIFOLD_SOLID_BREP('torus',#60);ENDSEC;END-ISO-10303-21;";
    let r = read(text).unwrap();
    assert_eq!(r[0].name, "torus");
    assert!(is_watertight(&r[0].mesh));
    assert_close(volume(&r[0].mesh), 2.0 * PI * PI * 10.0 * 9.0, 0.01);
}
