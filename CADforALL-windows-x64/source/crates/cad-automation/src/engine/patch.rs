//! JSON helpers for raw feature definitions: RFC 7386 merge patch and
//! `{"$face": selector}` / `{"$edges": selector}` placeholders that are
//! replaced by persistent `FaceRef` / `EdgeRef` JSON.

use super::Ctx;
use crate::protocol::CmdResult;
use serde_json::Value;

/// Apply an RFC 7386 merge patch (null deletes a key, objects merge, everything else replaces).
pub fn merge_patch(target: &mut Value, patch: &Value) {
    match patch {
        Value::Object(p) => {
            if !target.is_object() {
                *target = Value::Object(Default::default());
            }
            let t = target.as_object_mut().expect("object");
            for (k, v) in p {
                if v.is_null() {
                    t.remove(k);
                } else {
                    merge_patch(t.entry(k.clone()).or_insert(Value::Null), v);
                }
            }
        }
        other => *target = other.clone(),
    }
}

enum Placeholder {
    Face,
    Faces,
    Edge,
    Edges,
}

fn placeholder(v: &Value) -> Option<(Placeholder, &Value)> {
    let o = v.as_object()?;
    if o.len() != 1 {
        return None;
    }
    let (k, sel) = o.iter().next()?;
    let p = match k.as_str() {
        "$face" => Placeholder::Face,
        "$faces" => Placeholder::Faces,
        "$edge" => Placeholder::Edge,
        "$edges" => Placeholder::Edges,
        _ => return None,
    };
    Some((p, sel))
}

impl Ctx<'_> {
    /// Replace selector placeholders in a raw definition. `$faces`/`$edges`
    /// inside arrays splice every match; `$face`/`$edge` need exactly one.
    pub fn expand_placeholders(&self, v: &mut Value) -> CmdResult<()> {
        match v {
            Value::Array(items) => {
                let mut out = Vec::with_capacity(items.len());
                for mut it in std::mem::take(items) {
                    match placeholder(&it) {
                        Some((Placeholder::Faces, sel)) => {
                            for f in self.select_faces(sel)? {
                                out.push(serde_json::to_value(f).expect("faceref"));
                            }
                        }
                        Some((Placeholder::Edges, sel)) => {
                            for e in self.select_edges(sel)? {
                                out.push(serde_json::to_value(e).expect("edgeref"));
                            }
                        }
                        _ => {
                            self.expand_placeholders(&mut it)?;
                            out.push(it);
                        }
                    }
                }
                *items = out;
            }
            Value::Object(_) => match placeholder(v) {
                Some((Placeholder::Face | Placeholder::Faces, sel)) => {
                    let f = self.select_one_face(sel)?;
                    *v = serde_json::to_value(f).expect("faceref");
                }
                Some((Placeholder::Edge | Placeholder::Edges, sel)) => {
                    let e = self.select_one_edge(sel)?;
                    *v = serde_json::to_value(e).expect("edgeref");
                }
                None => {
                    if let Value::Object(m) = v {
                        for x in m.values_mut() {
                            self.expand_placeholders(x)?;
                        }
                    }
                }
            },
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn merge_patch_rfc_examples() {
        let mut t = json!({"a": "b", "c": {"d": "e", "f": "g"}});
        merge_patch(&mut t, &json!({"a": "z", "c": {"f": null}}));
        assert_eq!(t, json!({"a": "z", "c": {"d": "e"}}));
        let mut t = json!({"a": [1]});
        merge_patch(&mut t, &json!({"a": [2, 3]}));
        assert_eq!(t, json!({"a": [2, 3]}));
    }
}
