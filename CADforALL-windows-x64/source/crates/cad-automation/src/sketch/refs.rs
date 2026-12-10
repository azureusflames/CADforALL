//! Resolving entity references in sketch constraint specs.
//!
//! * integer — index into this command's `entities` list (its main entity);
//!   in `add_sketch_constraint` (no entity list) a raw sketch entity id.
//! * `"2"`, `"2.center"`, `"0.side1"`, `"3.start"` — index + named part.
//! * `"id:17"`, `"id:17.start"` — raw sketch entity id (+ part).
//! * `"origin"`, `"x_axis"`, `"y_axis"` — fixed datum geometry.

use super::spec::Created;
use crate::protocol::args::EntRef;
use crate::protocol::{CmdError, CmdResult};
use cad_core::DVec2;
use cad_sketch::{Geometry, Sketch};

pub struct Scope<'a> {
    pub created: &'a [Created],
    pub ints_are_indices: bool,
}

/// Named sub-part of a raw entity (start/end/center).
fn raw_part(sk: &Sketch, id: u64, part: &str) -> Option<u64> {
    let g = sk.geometry(id)?;
    match (g, part) {
        (Geometry::Line { p1, .. }, "start" | "p1") => Some(*p1),
        (Geometry::Line { p2, .. }, "end" | "p2") => Some(*p2),
        (Geometry::Arc { start, .. }, "start") => Some(*start),
        (Geometry::Arc { end, .. }, "end") => Some(*end),
        (Geometry::Arc { center, .. } | Geometry::Circle { center, .. } | Geometry::Ellipse { center, .. }, "center") => Some(*center),
        _ => None,
    }
}

fn datum_point(sk: &mut Sketch, at: DVec2) -> u64 {
    let found = sk.entities.values().find(|e| e.external && e.construction && matches!(e.geom, Geometry::Point { pos } if (pos - at).length() < 1e-12));
    if let Some(e) = found {
        return e.id;
    }
    let id = sk.add_point(at);
    sk.set_construction(id, true);
    sk.set_external(id, true);
    id
}

fn datum_line(sk: &mut Sketch, dir: DVec2) -> u64 {
    let o = datum_point(sk, DVec2::ZERO);
    let tip = datum_point(sk, dir * 10.0);
    let found = sk.entities.values().find(|e| matches!(e.geom, Geometry::Line { p1, p2 } if p1 == o && p2 == tip));
    if let Some(e) = found {
        return e.id;
    }
    let id = sk.add_line_between(o, tip);
    sk.set_construction(id, true);
    sk.set_external(id, true);
    id
}

fn exists(sk: &Sketch, id: u64) -> CmdResult<u64> {
    if sk.entities.contains_key(&id) {
        Ok(id)
    } else {
        Err(CmdError::not_found(format!("sketch entity id {id} does not exist")).with_hint("get_sketch lists entity ids"))
    }
}

impl Scope<'_> {
    fn index(&self, i: usize) -> CmdResult<&Created> {
        self.created.get(i).ok_or_else(|| {
            CmdError::invalid(format!("entity index {i} is out of range (this command drew {} entities)", self.created.len()))
                .with_hint("indices are 0-based positions in \"entities\"; use \"id:<n>\" for existing sketch entities")
        })
    }

    pub fn resolve(&self, sk: &mut Sketch, r: &EntRef) -> CmdResult<u64> {
        match r {
            EntRef::Index(n) if self.ints_are_indices => Ok(self.index(*n as usize)?.main),
            EntRef::Index(n) => exists(sk, *n),
            EntRef::Text(t) => self.resolve_text(sk, t.trim()),
        }
    }

    fn resolve_text(&self, sk: &mut Sketch, t: &str) -> CmdResult<u64> {
        match t.to_ascii_lowercase().as_str() {
            "origin" => return Ok(datum_point(sk, DVec2::ZERO)),
            "x_axis" | "xaxis" | "x" => return Ok(datum_line(sk, DVec2::X)),
            "y_axis" | "yaxis" | "y" => return Ok(datum_line(sk, DVec2::Y)),
            _ => {}
        }
        let (head, part) = match t.split_once('.') {
            Some((h, p)) => (h, Some(p.trim().to_ascii_lowercase())),
            None => (t, None),
        };
        let bad = || CmdError::bad(format!("invalid entity reference \"{t}\"")).with_hint("use 0, \"0.start\", \"1.center\", \"2.side0\", \"id:17\", \"origin\", \"x_axis\" or \"y_axis\"");
        if let Some(raw) = head.strip_prefix("id:") {
            let id = exists(sk, raw.trim().parse().map_err(|_| bad())?)?;
            return match part {
                None => Ok(id),
                Some(p) => raw_part(sk, id, &p).ok_or_else(|| CmdError::invalid(format!("entity {id} has no part \"{p}\" (try start, end, center)"))),
            };
        }
        let n: u64 = head.parse().map_err(|_| bad())?;
        if !self.ints_are_indices {
            let id = exists(sk, n)?;
            return match part {
                None => Ok(id),
                Some(p) => raw_part(sk, id, &p).ok_or_else(|| CmdError::invalid(format!("entity {id} has no part \"{p}\""))),
            };
        }
        let c = self.index(n as usize)?;
        match part {
            None => Ok(c.main),
            Some(p) => c.part(&p).ok_or_else(|| {
                let names: Vec<&str> = c.parts.iter().map(|(k, _)| k.as_str()).collect();
                CmdError::invalid(format!("entity {n} ({}) has no part \"{p}\"", c.kind)).with_hint(format!("parts: {}", names.join(", ")))
            }),
        }
    }
}
