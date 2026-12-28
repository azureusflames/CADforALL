//! Tree-walking evaluator with dimensional analysis.

use crate::ast::{BinaryOp, Expr, ExprKind, UnaryOp, UnitSuffix};
use crate::context::EvalContext;
use crate::dimension::{Dim, Quantity};
use crate::error::{ErrorKind, ExprError, Span};
use crate::functions::{Function, apply};
use crate::parser::parse;
use crate::value::{Value, coerce, power, unify};

/// Parse and evaluate `src`, returning the value in internal units (mm / rad)
/// for the `expected` dimension. Bare numbers take the document default unit.
pub fn evaluate(src: &str, ctx: &EvalContext, expected: Dim) -> Result<f64, ExprError> {
    eval_expr(&parse(src)?, ctx, expected)
}

/// Parse and evaluate `src`, inferring the dimension (bare numbers are unitless).
pub fn evaluate_quantity(src: &str, ctx: &EvalContext) -> Result<Quantity, ExprError> {
    eval_expr_quantity(&parse(src)?, ctx)
}

/// Evaluate a parsed expression for the `expected` dimension.
pub fn eval_expr(e: &Expr, ctx: &EvalContext, expected: Dim) -> Result<f64, ExprError> {
    let v = eval_node(e, ctx)?;
    finite(coerce(v, expected, ctx.units, e.span)?, e.span)
}

/// Evaluate a parsed expression, inferring its dimension.
pub fn eval_expr_quantity(e: &Expr, ctx: &EvalContext) -> Result<Quantity, ExprError> {
    let v = eval_node(e, ctx)?;
    finite(v.value, e.span)?;
    Ok(v.quantity())
}

fn finite(v: f64, span: Span) -> Result<f64, ExprError> {
    if v.is_finite() { Ok(v) } else { Err(ExprError::new(ErrorKind::NotFinite, span)) }
}

fn unit_value(value: f64, u: UnitSuffix) -> Value {
    let dim = u.unit.dim.pow(u.power as f64).unwrap_or(u.unit.dim);
    Value::new(value * u.unit.factor.powi(u.power as i32), dim)
}

fn eval_node(e: &Expr, ctx: &EvalContext) -> Result<Value, ExprError> {
    let val = match &e.kind {
        ExprKind::Literal { value, unit: None } => Value::bare(*value),
        ExprKind::Literal { value, unit: Some(u) } => unit_value(*value, *u),
        ExprKind::Constant(c) => Value::bare(c.value()),
        ExprKind::Variable { name, .. } => ctx
            .vars
            .lookup(name)
            .map(|q| Value::new(q.value, q.dim))
            .ok_or_else(|| ExprError::new(ErrorKind::UnknownVariable(name.clone()), e.span))?,
        ExprKind::WithUnit(inner, u) => {
            let v = eval_node(inner, ctx)?;
            if !v.dim.is_unitless() {
                let msg = format!("cannot apply unit '{}' to a value that is already {}", u.unit.name, v.dim);
                return Err(ExprError::new(ErrorKind::Domain(msg), e.span));
            }
            unit_value(v.value, *u)
        }
        ExprKind::Unary(op, inner) => {
            let v = eval_node(inner, ctx)?;
            match op {
                UnaryOp::Neg => v.with(-v.value),
                UnaryOp::Plus => v,
                UnaryOp::Not => Value::boolean(!v.truthy()),
            }
        }
        ExprKind::Binary(op, a, b) => binary(*op, a, b, ctx, e.span)?,
        ExprKind::Ternary(c, a, b) => choose(c, a, b, ctx)?,
        ExprKind::Call(Function::If, args) => choose(&args[0], &args[1], &args[2], ctx)?,
        ExprKind::Call(f, args) => {
            let vals = args.iter().map(|a| eval_node(a, ctx)).collect::<Result<Vec<_>, _>>()?;
            apply(*f, vals, ctx.units, e.span)?
        }
    };
    finite(val.value, e.span)?;
    Ok(val)
}

fn choose(c: &Expr, a: &Expr, b: &Expr, ctx: &EvalContext) -> Result<Value, ExprError> {
    if eval_node(c, ctx)?.truthy() { eval_node(a, ctx) } else { eval_node(b, ctx) }
}

fn binary(op: BinaryOp, a: &Expr, b: &Expr, ctx: &EvalContext, span: Span) -> Result<Value, ExprError> {
    use BinaryOp::*;
    let l = eval_node(a, ctx)?;
    // Short-circuit logic.
    match op {
        And if !l.truthy() => return Ok(Value::boolean(false)),
        Or if l.truthy() => return Ok(Value::boolean(true)),
        And | Or => return Ok(Value::boolean(eval_node(b, ctx)?.truthy())),
        _ => {}
    }
    let r = eval_node(b, ctx)?;
    let bare = l.bare && r.bare;
    let overflow = || ExprError::new(ErrorKind::Domain("unit exponent is too large".into()), span);
    match op {
        Add | Sub | Mod | Lt | Le | Gt | Ge | Eq | Ne => additive(op, l, r, ctx, span),
        Mul => {
            let dim = l.dim.checked_mul(r.dim).ok_or_else(overflow)?;
            Ok(Value { value: l.value * r.value, dim, bare })
        }
        Div => {
            if r.value == 0.0 {
                return Err(ExprError::new(ErrorKind::DivisionByZero, b.span));
            }
            let dim = l.dim.checked_div(r.dim).ok_or_else(overflow)?;
            Ok(Value { value: l.value / r.value, dim, bare })
        }
        Pow => power(l, r, span),
        And | Or => unreachable!(),
    }
}

/// Operators requiring equal dimensions on both sides.
fn additive(op: BinaryOp, l: Value, r: Value, ctx: &EvalContext, span: Span) -> Result<Value, ExprError> {
    use BinaryOp::*;
    let verb = match op {
        Add => "add",
        Sub => "subtract",
        Mod => "take the remainder of",
        _ => "compare",
    };
    let bare = l.bare && r.bare;
    let mut v = [l, r];
    let dim = unify(&mut v, ctx.units, verb, span)?;
    let (x, y) = (v[0].value, v[1].value);
    let eq = (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0);
    Ok(match op {
        Add => Value { value: x + y, dim, bare },
        Sub => Value { value: x - y, dim, bare },
        Mod => {
            if y == 0.0 {
                return Err(ExprError::new(ErrorKind::DivisionByZero, span));
            }
            Value { value: x % y, dim, bare }
        }
        Lt => Value::boolean(x < y && !eq),
        Le => Value::boolean(x < y || eq),
        Gt => Value::boolean(x > y && !eq),
        Ge => Value::boolean(x > y || eq),
        Eq => Value::boolean(eq),
        Ne => Value::boolean(!eq),
        _ => unreachable!(),
    })
}
