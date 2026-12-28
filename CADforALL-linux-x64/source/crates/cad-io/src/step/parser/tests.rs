use super::*;

const SRC: &str = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('demo'),'2;1');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));\nENDSEC;\nDATA;\n\
#1=CARTESIAN_POINT('it''s',(0.,1.5,-2.E-3));\n/* comment */\n#2=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));\n\
#3=UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-07),#2,'d','\\X2\\00E9\\X0\\t');\n#4=GARBAGE((;\n#5=DIRECTION('',(1,0,0));\nENDSEC;\nEND-ISO-10303-21;\n";

#[test]
fn parses_simple_complex_typed() {
    let f = parse(SRC).unwrap();
    assert_eq!(f.schema(), vec!["AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }".to_string()]);
    let p = f.get(1).unwrap();
    assert_eq!(p.kind(), "CARTESIAN_POINT");
    assert_eq!(p.name(), "it's");
    let c: Vec<f64> = p.arg(1).unwrap().as_list().unwrap().iter().filter_map(|v| v.as_f64()).collect();
    assert_eq!(c, vec![0.0, 1.5, -2e-3]);
    let u = f.get(2).unwrap();
    assert!(u.is_complex() && u.has("SI_UNIT"));
    assert_eq!(u.part("SI_UNIT").unwrap()[0].as_enum(), Some("MILLI"));
    let m = f.get(3).unwrap();
    assert_eq!(m.arg(0).unwrap().as_f64(), Some(1e-7));
    assert_eq!(m.arg(3).unwrap().as_str(), Some("ét"));
    assert!(f.get(4).is_none());
    assert_eq!(f.errors, 1);
    assert!(f.get(5).is_some(), "parser resynchronises after a bad instance");
}

#[test]
fn truncated_never_panics() {
    for cut in 0..SRC.len() {
        if SRC.is_char_boundary(cut) {
            let _ = parse(&SRC[..cut]);
        }
    }
    assert!(parse("hello world").is_err());
    let deep = format!("ISO-10303-21;DATA;#1=X({}1{});ENDSEC;", "(".repeat(1000), ")".repeat(1000));
    let f = parse(&deep).unwrap();
    assert_eq!(f.errors, 1);

    // Unterminated binary literal `"` and mid-UTF-8 control escape sequences must never panic.
    let _ = parse("ISO-10303-21;DATA;#1=X(\"0101");
    let utf8_escapes = "ISO-10303-21;DATA;#1=CARTESIAN_POINT('\\S\\é\\X\\é\\X2\\00é',(0.,0.,0.));ENDSEC;END-ISO-10303-21;";
    assert!(parse(utf8_escapes).is_ok());

    // Cyclic ORIENTED_CLOSED_SHELL and invalid B_SPLINE_CURVE degree > n_cp must not overflow or panic.
    let bad_topo = "ISO-10303-21;HEADER;ENDSEC;DATA;\
#1=ORIENTED_CLOSED_SHELL('',*,#2,.T.);\
#2=ORIENTED_CLOSED_SHELL('',*,#1,.T.);\
#3=MANIFOLD_SOLID_BREP('cyc',#1);\
#4=CARTESIAN_POINT('',(0.,0.,0.));\
#5=CARTESIAN_POINT('',(1.,0.,0.));\
#6=BEZIER_CURVE('',5,(#4,#5),.UNSPECIFIED.,.F.,.F.);\
#7=EDGE_CURVE('',#4,#5,#6,.T.);\
ENDSEC;END-ISO-10303-21;";
    let _ = crate::step::read(bad_topo);
}
