mod common;
use cad_expr::*;
use common::*;

fn table() -> VariableTable {
    let mut t = VariableTable::new();
    t.add("width", "20mm", Some("overall width")).unwrap();
    t.add("#height", "#width * 2", None).unwrap();
    t.add("area", "width * height", None).unwrap();
    t
}

#[test]
fn evaluates_in_dependency_order() {
    let mut t = VariableTable::new();
    t.add("c", "b + 1mm", None).unwrap();
    t.add("b", "a * 2", None).unwrap();
    t.add("a", "5mm", None).unwrap();
    assert!(t.evaluate_all(MM_DEG).is_empty());
    assert_close(t.value("c").unwrap().value, 11.0);
    assert_eq!(t.evaluation_order().unwrap(), vec!["a", "b", "c"]);
    assert_eq!(t.names(), vec!["c", "b", "a"]); // table order preserved
}

#[test]
fn cached_values_and_lookup() {
    let mut t = table();
    assert!(t.evaluate_all(MM_DEG).is_empty());
    let a = t.get("area").unwrap().value().unwrap();
    assert_eq!(a.dim, Dim::AREA);
    assert_close(a.value, 800.0);
    assert_eq!(t.get("#width").unwrap().description(), Some("overall width"));
    let ctx = EvalContext::with_vars(MM_DEG, &t);
    assert_close(evaluate("#height + 1", &ctx, Dim::LENGTH).unwrap(), 41.0);
}

#[test]
fn declared_dimension_uses_default_units() {
    let mut t = VariableTable::new();
    t.add_with_dim("w", "2", Dim::LENGTH, None).unwrap();
    t.add_with_dim("bad", "3deg", Dim::LENGTH, None).unwrap();
    let errs = t.evaluate_all(IN_RAD);
    assert_close(t.value("w").unwrap().value, 50.8);
    assert_eq!(errs.len(), 1);
    assert_eq!(errs[0].0, "bad");
    assert!(t.get("bad").unwrap().error().is_some());
}

#[test]
fn cycles_are_rejected() {
    let mut t = table();
    let e = t.set_expression("width", "area / 1mm").unwrap_err();
    assert!(matches!(e, TableError::Cycle(ref c) if c.first().map(String::as_str) == Some("width")));
    assert_eq!(t.get("width").unwrap().expression(), "20mm"); // unchanged
    assert!(matches!(t.add("x", "x + 1", None).unwrap_err(), TableError::Cycle(_)));
    assert!(t.evaluation_order().is_ok());
}

#[test]
fn cycles_from_deserialized_data_are_reported() {
    let json = r#"{"vars":[{"name":"a","expression":"b"},{"name":"b","expression":"a"},
        {"name":"c","expression":"a + 1"},{"name":"d","expression":"1mm"}]}"#;
    let mut t: VariableTable = serde_json::from_str(json).unwrap();
    assert!(matches!(t.evaluation_order(), Err(TableError::Cycle(_))));
    let errs = t.evaluate_all(MM_DEG);
    assert_eq!(errs.len(), 3);
    assert!(matches!(t.get("a").unwrap().error().unwrap().kind, ErrorKind::Cycle(_)));
    assert!(matches!(t.get("c").unwrap().error().unwrap().kind, ErrorKind::DependencyError(_)));
    assert_close(t.value("d").unwrap().value, 1.0);
}

#[test]
fn errors_propagate_to_dependents() {
    let mut t = VariableTable::new();
    t.add("a", "1mm + 1deg", None).unwrap();
    t.add("b", "a * 2", None).unwrap();
    t.add("c", "missing + 1", None).unwrap();
    let errs = t.evaluate_all(MM_DEG);
    assert_eq!(errs.len(), 3);
    assert_eq!(t.get("b").unwrap().error().unwrap().kind, ErrorKind::DependencyError("a".into()));
    assert_eq!(t.get("c").unwrap().error().unwrap().kind, ErrorKind::UnknownVariable("missing".into()));
}

#[test]
fn rename_updates_references() {
    let mut t = table();
    let changed = t.rename("width", "w").unwrap();
    assert_eq!(changed, vec!["height", "area"]);
    assert_eq!(t.get("height").unwrap().expression(), "#w * 2");
    assert_eq!(t.get("area").unwrap().expression(), "w * height");
    assert!(t.get("width").is_none());
    assert!(t.evaluate_all(MM_DEG).is_empty());
    assert_close(t.value("area").unwrap().value, 800.0);
    assert!(matches!(t.rename("w", "height"), Err(TableError::Duplicate(_))));
    assert!(matches!(t.rename("w", "mm"), Err(TableError::InvalidName { .. })));
    assert!(matches!(t.rename("nope", "x"), Err(TableError::NotFound(_))));
    assert_eq!(t.rename("#w", "w").unwrap(), Vec::<String>::new());
}

#[test]
fn delete_checks_references() {
    let mut t = table();
    assert_eq!(t.dependents("width"), vec!["height", "area"]);
    assert_eq!(t.dependencies("area"), vec!["width", "height"]);
    match t.remove("width").unwrap_err() {
        TableError::InUse { users, .. } => assert_eq!(users, vec!["height", "area"]),
        e => panic!("{e}"),
    }
    assert!(t.remove("area").is_ok());
    assert!(t.force_remove("width").is_ok());
    assert_eq!(t.len(), 1);
}

#[test]
fn name_validation() {
    let mut t = VariableTable::new();
    for bad in ["", "1x", "pi", "e", "mm", "in", "a-b", "a b"] {
        assert!(matches!(t.add(bad, "1", None), Err(TableError::InvalidName { .. })), "{bad}");
    }
    t.add("x", "1", None).unwrap();
    assert!(matches!(t.add("#x", "2", None), Err(TableError::Duplicate(_))));
    assert!(matches!(t.add("y", "1 +", None), Err(TableError::Expr(_))));
}

#[test]
fn referenced_variables_fn() {
    assert_eq!(referenced_variables("#a + b * max(#a, c) + pi").unwrap(), vec!["a", "b", "c"]);
    assert!(referenced_variables("(").is_err());
}

#[test]
fn ordering_and_metadata() {
    let mut t = table();
    t.move_to("area", 0).unwrap();
    assert_eq!(t.names(), vec!["area", "width", "height"]);
    t.set_description("area", Some("a")).unwrap();
    t.set_dim("width", Some(Dim::LENGTH)).unwrap();
    assert_eq!(t.get("width").unwrap().declared_dim(), Some(Dim::LENGTH));
}

#[test]
fn serde_roundtrip() {
    let mut t = table();
    t.evaluate_all(MM_DEG);
    let s = serde_json::to_string(&t).unwrap();
    let back: VariableTable = serde_json::from_str(&s).unwrap();
    assert_eq!(back.names(), t.names());
    assert_eq!(back.value("area"), t.value("area"));
    assert_eq!(back.get("width").unwrap().description(), Some("overall width"));
}

#[test]
fn set_creates_or_updates() {
    let mut t = VariableTable::default();
    t.set("#w", "10mm").unwrap();
    t.set("h", "#w * 3").unwrap();
    t.set("w", "20mm").unwrap();
    let vals = t.evaluated_values(MM_DEG);
    assert_close(vals["h"].value, 60.0);
    assert!(t.get("h").unwrap().value().is_none()); // cache untouched
    // Rejections leave the table unchanged.
    assert!(t.set("h", "1 +").is_err());
    assert!(t.set("w", "h").is_err()); // cycle
    assert!(t.set("bad", "1mm + 1deg").is_err()); // dimension
    assert!(t.set("bad", "nope * 2").is_err()); // unknown variable
    assert_eq!(t.len(), 2);
    assert_eq!(t.get("h").unwrap().expression(), "#w * 3");
    let msg = t.set("bad", "1mm + 1deg").unwrap_err().to_string();
    assert_eq!(msg, "cannot add length and angle (at column 1)");
}
