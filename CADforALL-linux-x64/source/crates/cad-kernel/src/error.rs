//! Kernel error type.

use thiserror::Error;

#[derive(Debug, Clone, Error)]
pub enum KernelError {
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("profile is empty or degenerate")]
    EmptyProfile,
    #[error("boolean failed: {0}")]
    Boolean(String),
    #[error("result is empty")]
    EmptyResult,
    #[error("reference not found: {0}")]
    MissingReference(String),
    #[error("operation failed: {0}")]
    Failed(String),
    #[error("not implemented: {0}")]
    NotImplemented(String),
}

pub type KResult<T> = Result<T, KernelError>;

impl From<cad_mesh::MeshError> for KernelError {
    fn from(e: cad_mesh::MeshError) -> Self {
        match e {
            cad_mesh::MeshError::Empty => KernelError::EmptyResult,
            other => KernelError::Boolean(other.to_string()),
        }
    }
}

pub(crate) fn invalid<T>(msg: impl Into<String>) -> KResult<T> {
    Err(KernelError::InvalidInput(msg.into()))
}
