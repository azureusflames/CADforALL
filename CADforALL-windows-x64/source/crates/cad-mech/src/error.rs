//! Error type of the mechanical generators.

use thiserror::Error;

#[derive(Debug, Clone, Error, PartialEq)]
pub enum MechError {
    /// A parameter is out of range or the combination is impossible.
    #[error("{0}")]
    Invalid(String),
    /// The kernel failed to build or combine the solid.
    #[error("kernel: {0}")]
    Kernel(String),
}

impl From<cad_kernel::KernelError> for MechError {
    fn from(e: cad_kernel::KernelError) -> Self {
        MechError::Kernel(e.to_string())
    }
}

pub type MResult<T> = Result<T, MechError>;

/// Shorthand for an `Invalid` error.
pub fn invalid<T>(msg: impl Into<String>) -> MResult<T> {
    Err(MechError::Invalid(msg.into()))
}
