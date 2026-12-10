//! Minimal STEP Part 21 entity writer.

use cad_core::DVec3;
use std::collections::HashMap;

pub struct StepWriter {
    pub lines: Vec<String>,
    next: usize,
    points: HashMap<[u64; 3], usize>,
}

/// Format a STEP real (always with a decimal point).
pub fn real(x: f64) -> String {
    if x == 0.0 || !x.is_finite() {
        return "0.".into();
    }
    let s = format!("{:.15E}", x);
    // Rust gives e.g. "1.500000000000000E0"; STEP accepts that form.
    s
}

pub fn ref_list(ids: &[usize]) -> String {
    ids.iter().map(|i| format!("#{i}")).collect::<Vec<_>>().join(",")
}

pub fn esc(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii() && !c.is_control()).collect::<String>().replace('\'', "''")
}

impl Default for StepWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl StepWriter {
    pub fn new() -> Self {
        StepWriter { lines: Vec::new(), next: 1, points: HashMap::new() }
    }
    /// Add an entity body (e.g. `LINE('',#1,#2)`), returning its id.
    pub fn add(&mut self, body: impl AsRef<str>) -> usize {
        let id = self.next;
        self.next += 1;
        self.lines.push(format!("#{id}={};", body.as_ref()));
        id
    }
    pub fn point(&mut self, p: DVec3) -> usize {
        let key = [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()];
        if let Some(&id) = self.points.get(&key) {
            return id;
        }
        let id = self.add(format!("CARTESIAN_POINT('',({},{},{}))", real(p.x), real(p.y), real(p.z)));
        self.points.insert(key, id);
        id
    }
    pub fn direction(&mut self, d: DVec3) -> usize {
        let d = d.normalize();
        self.add(format!("DIRECTION('',({},{},{}))", real(d.x), real(d.y), real(d.z)))
    }
    pub fn axis2(&mut self, origin: DVec3, z: DVec3, x: DVec3) -> usize {
        let z = z.normalize();
        let mut xx = x - z * x.dot(z);
        if xx.length_squared() < 1e-20 {
            xx = cad_core::any_perpendicular(z);
        }
        let (o, zd, xd) = (self.point(origin), self.direction(z), self.direction(xx));
        self.add(format!("AXIS2_PLACEMENT_3D('',#{o},#{zd},#{xd})"))
    }

    /// Complete Part 21 file text.
    pub fn finish(&self, file_name: &str) -> String {
        let mut out = String::new();
        out.push_str("ISO-10303-21;\nHEADER;\n");
        out.push_str("FILE_DESCRIPTION(('CADforALL model'),'2;1');\n");
        out.push_str(&format!(
            "FILE_NAME('{}','2026-01-01T00:00:00',(''),(''),'CADforALL','CADforALL','');\n",
            esc(file_name)
        ));
        out.push_str("FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));\nENDSEC;\nDATA;\n");
        for l in &self.lines {
            out.push_str(l);
            out.push('\n');
        }
        out.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
        out
    }
}
