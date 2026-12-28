//! Read access to (normalised) geometry from a solver parameter vector.

use crate::error::{SketchError, SketchResult};
use crate::geom::convert::build_curve2;
use crate::model::{Geometry, ParamKey, Sketch};
use cad_core::DVec2;
use cad_geom::Curve2;
use std::collections::HashMap;

pub(crate) struct View<'a> {
    pub sk: &'a Sketch,
    pub index: &'a HashMap<ParamKey, usize>,
    pub x: &'a [f64],
    /// Reference parameter vector (nominal iterate during finite-difference
    /// Jacobian evaluation; equal to `x` during residual evaluation).
    pub x_ref: &'a [f64],
    /// 1 / characteristic length: converts mm values to normalised units.
    pub inv_scale: f64,
}

fn wrong(id: u64, expected: &'static str) -> SketchError {
    SketchError::WrongType { id, expected }
}

impl<'a> View<'a> {
    pub fn ref_view(&self) -> View<'a> {
        View { x: self.x_ref, ..*self }
    }
    pub fn val(&self, entity: u64, slot: u8) -> SketchResult<f64> {
        self.index.get(&ParamKey { entity, slot }).map(|i| self.x[*i]).ok_or(SketchError::UnknownEntity(entity))
    }

    pub fn geom(&self, id: u64) -> SketchResult<&Geometry> {
        self.sk.geometry(id).ok_or(SketchError::UnknownEntity(id))
    }

    pub fn point(&self, id: u64) -> SketchResult<DVec2> {
        match self.geom(id)? {
            Geometry::Point { .. } => Ok(DVec2::new(self.val(id, 0)?, self.val(id, 1)?)),
            _ => Err(wrong(id, "point")),
        }
    }

    pub fn line(&self, id: u64) -> SketchResult<(DVec2, DVec2)> {
        match self.geom(id)? {
            Geometry::Line { p1, p2 } => Ok((self.point(*p1)?, self.point(*p2)?)),
            // a text acts as a unit direction line along its baseline (rotation is
            // stored normalised like every parameter: radians = value * scale)
            Geometry::Text(t) => {
                let a = self.point(t.anchor)?;
                let rot = self.val(id, 0)? / self.inv_scale;
                Ok((a, a + DVec2::new(rot.cos(), rot.sin())))
            }
            _ => Err(wrong(id, "line")),
        }
    }

    /// Centre and radius of a circle or arc.
    pub fn circle(&self, id: u64) -> SketchResult<(DVec2, f64)> {
        match self.geom(id)? {
            Geometry::Circle { center, .. } => Ok((self.point(*center)?, self.val(id, 0)?)),
            Geometry::Arc { center, start, .. } => {
                let c = self.point(*center)?;
                Ok((c, (self.point(*start)? - c).length()))
            }
            _ => Err(wrong(id, "circle or arc")),
        }
    }

    /// Centre of a point / circle / arc / ellipse.
    pub fn center(&self, id: u64) -> SketchResult<DVec2> {
        match self.geom(id)? {
            Geometry::Point { .. } => self.point(id),
            Geometry::Circle { center, .. } | Geometry::Arc { center, .. } | Geometry::Ellipse { center, .. } => self.point(*center),
            _ => Err(wrong(id, "entity with a centre")),
        }
    }

    /// (centre, major semi-axis vector, minor radius) of an ellipse.
    pub fn ellipse(&self, id: u64) -> SketchResult<(DVec2, DVec2, f64)> {
        match self.geom(id)? {
            Geometry::Ellipse { center, major, .. } => {
                let c = self.point(*center)?;
                Ok((c, self.point(*major)? - c, self.val(id, 0)?))
            }
            _ => Err(wrong(id, "ellipse")),
        }
    }

    /// Full curve evaluated from the parameter vector.
    pub fn curve(&self, id: u64) -> SketchResult<Curve2> {
        let g = self.geom(id)?;
        let scalar = match g {
            Geometry::Circle { .. } | Geometry::Ellipse { .. } => self.val(id, 0)?,
            _ => 0.0,
        };
        build_curve2(g, &|p| self.point(p).ok(), scalar).ok_or(wrong(id, "curve"))
    }
}
