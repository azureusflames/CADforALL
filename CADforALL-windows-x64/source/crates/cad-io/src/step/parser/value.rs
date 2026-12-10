//! Parsed values and the entity graph.

use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// `#123`
    Ref(u64),
    Int(i64),
    Real(f64),
    Str(String),
    /// `.ENUM.` (without the dots)
    Enum(String),
    List(Vec<Value>),
    /// Typed parameter, e.g. `LENGTH_MEASURE(1.0)`.
    Typed(String, Vec<Value>),
    /// `$`
    Null,
    /// `*`
    Derived,
}

impl Value {
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Real(v) => Some(*v),
            Value::Int(v) => Some(*v as f64),
            Value::Typed(_, a) if a.len() == 1 => a[0].as_f64(),
            _ => None,
        }
    }
    pub fn as_ref_id(&self) -> Option<u64> {
        match self {
            Value::Ref(r) => Some(*r),
            _ => None,
        }
    }
    pub fn as_list(&self) -> Option<&[Value]> {
        match self {
            Value::List(l) => Some(l),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_enum(&self) -> Option<&str> {
        match self {
            Value::Enum(s) => Some(s),
            _ => None,
        }
    }
    /// `.T.` → true, `.F.` → false.
    pub fn as_bool(&self) -> Option<bool> {
        match self.as_enum()? {
            "T" | "TRUE" => Some(true),
            "F" | "FALSE" => Some(false),
            _ => None,
        }
    }
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(v) => Some(*v),
            Value::Real(v) if v.fract() == 0.0 && v.abs() < 1e15 => Some(*v as i64),
            _ => None,
        }
    }
    /// All entity references contained (recursively).
    pub fn refs(&self, out: &mut Vec<u64>) {
        match self {
            Value::Ref(r) => out.push(*r),
            Value::List(l) | Value::Typed(_, l) => l.iter().for_each(|v| v.refs(out)),
            _ => {}
        }
    }
}

/// An entity instance. Simple instances have one part; complex instances
/// (`#1=(A(...)B(...));`) have one part per partial entity.
#[derive(Clone, Debug, PartialEq)]
pub struct Entity {
    pub id: u64,
    pub parts: Vec<(String, Vec<Value>)>,
}

impl Entity {
    /// Type name of a simple instance (first part for complex ones).
    pub fn kind(&self) -> &str {
        self.parts.first().map(|p| p.0.as_str()).unwrap_or("")
    }
    pub fn is_complex(&self) -> bool {
        self.parts.len() > 1
    }
    /// True if any part has this type name.
    pub fn has(&self, kind: &str) -> bool {
        self.parts.iter().any(|p| p.0 == kind)
    }
    pub fn part(&self, kind: &str) -> Option<&[Value]> {
        self.parts.iter().find(|p| p.0 == kind).map(|p| p.1.as_slice())
    }
    /// Arguments of the first part.
    pub fn args(&self) -> &[Value] {
        self.parts.first().map(|p| p.1.as_slice()).unwrap_or(&[])
    }
    pub fn arg(&self, i: usize) -> Option<&Value> {
        self.args().get(i)
    }
    /// Name attribute (first string argument of the first part), if any.
    pub fn name(&self) -> &str {
        self.arg(0).and_then(|v| v.as_str()).unwrap_or("")
    }
}

#[derive(Clone, Debug, Default)]
pub struct StepFile {
    pub header: Vec<(String, Vec<Value>)>,
    pub entities: HashMap<u64, Entity>,
    /// Number of entity instances that could not be parsed.
    pub errors: usize,
}

impl StepFile {
    pub fn get(&self, id: u64) -> Option<&Entity> {
        self.entities.get(&id)
    }
    /// Follow a reference value.
    pub fn deref(&self, v: &Value) -> Option<&Entity> {
        self.get(v.as_ref_id()?)
    }
    /// All entities having a part of the given type, sorted by id.
    pub fn of_kind(&self, kind: &str) -> Vec<&Entity> {
        let mut v: Vec<&Entity> = self.entities.values().filter(|e| e.has(kind)).collect();
        v.sort_by_key(|e| e.id);
        v
    }
    /// Schema names from the FILE_SCHEMA header entry.
    pub fn schema(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (k, a) in &self.header {
            if k == "FILE_SCHEMA" {
                for v in a.iter().filter_map(|v| v.as_list()).flatten() {
                    if let Some(s) = v.as_str() {
                        out.push(s.to_string());
                    }
                }
            }
        }
        out
    }
}
