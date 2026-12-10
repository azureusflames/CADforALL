//! Variables and unit-aware expressions for CADforALL.
//!
//! * [`parse`] turns text such as `2 * #width + 10mm` into an [`Expr`].
//! * [`evaluate`] evaluates text to a value in internal units (mm / radians),
//!   checking it against an expected [`Dim`]; bare numbers take the document's
//!   default units (see [`DocUnits`]).
//! * [`VariableTable`] stores named variables with dependency tracking.
//! * [`format_value`] / [`parse_length`] etc. help UI input fields.
//!
//! Note on unit suffixes: a unit binds to its literal, so `10mm^2` is an *area*
//! of 10 mm², while `(10mm)^2` is 100 mm².

pub mod ast;
pub mod context;
pub mod dimension;
pub mod error;
pub mod eval;
pub mod format;
pub mod functions;
pub mod input;
pub mod lexer;
pub mod parser;
pub mod table;
pub mod units;
mod value;

pub use ast::{BinaryOp, Constant, Expr, ExprKind, UnaryOp, UnitSuffix};
pub use context::{DocUnits, EvalContext, NoVariables, VariableLookup};
pub use dimension::{Dim, Quantity};
pub use error::{ErrorKind, ExprError, Span, TableError};
pub use eval::{eval_expr, eval_expr_quantity, evaluate, evaluate_quantity};
pub use format::{format_angle, format_length, format_number, format_quantity, format_value, unit_label};
pub use functions::Function;
pub use input::{parse_angle, parse_input, parse_length, parse_number, reformat_input};
pub use parser::parse;
pub use table::{Variable, VariableTable, referenced_variables};
pub use units::{UnitDef, default_factor, lookup_unit};
