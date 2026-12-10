//! Context passed to feature executors.

use super::eval::Evaluator;
use super::state::RegenState;
use crate::ids::FeatureId;

pub struct Ctx<'a> {
    pub eval: &'a Evaluator,
    pub state: &'a mut RegenState,
    pub feature: FeatureId,
}
