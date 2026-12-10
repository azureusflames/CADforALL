use thiserror::Error;

#[derive(Debug, Clone, Error)]
pub enum RegenError {
    #[error("expression error in '{expr}': {msg}")]
    Expr { expr: String, msg: String },
    #[error("missing reference: {0}")]
    MissingRef(String),
    #[error("kernel: {0}")]
    Kernel(String),
    #[error("sketch: {0}")]
    Sketch(String),
    #[error("{0}")]
    Invalid(String),
}

impl From<cad_kernel::KernelError> for RegenError {
    fn from(e: cad_kernel::KernelError) -> Self {
        RegenError::Kernel(e.to_string())
    }
}

pub type RResult<T> = Result<T, RegenError>;
