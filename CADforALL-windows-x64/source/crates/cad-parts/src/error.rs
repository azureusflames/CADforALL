//! Errors of the standard-parts generators and the fit offset.

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum PartError {
    /// Unknown size, length out of range, impossible combination.
    #[error("{0}")]
    Invalid(String),
    /// The kernel failed to build or combine a solid.
    #[error("kernel: {0}")]
    Kernel(String),
}

pub type PResult<T> = Result<T, PartError>;

pub(crate) fn invalid<T>(msg: impl Into<String>) -> PResult<T> {
    Err(PartError::Invalid(msg.into()))
}

impl From<cad_kernel::KernelError> for PartError {
    fn from(e: cad_kernel::KernelError) -> Self {
        PartError::Kernel(e.to_string())
    }
}

impl From<cad_mech::MechError> for PartError {
    fn from(e: cad_mech::MechError) -> Self {
        match e {
            cad_mech::MechError::Invalid(m) => PartError::Invalid(m),
            cad_mech::MechError::Kernel(m) => PartError::Kernel(m),
        }
    }
}
