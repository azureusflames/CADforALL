//! Built-in functions.

use crate::context::DocUnits;
use crate::dimension::Dim;
use crate::error::{ErrorKind, ExprError, Span};
use crate::units::default_factor;
use crate::value::{Value, all_bare, power, unify};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Function {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Atan2,
    Sqrt,
    Abs,
    Min,
    Max,
    Floor,
    Ceil,
    Round,
    Pow,
    Exp,
    Ln,
    Log10,
    Hypot,
    Clamp,
    /// `if(cond, a, b)` — evaluated lazily by the evaluator.
    If,
}

impl Function {
    pub const ALL: [Function; 21] = [
        Self::Sin, Self::Cos, Self::Tan, Self::Asin, Self::Acos, Self::Atan, Self::Atan2,
        Self::Sqrt, Self::Abs, Self::Min, Self::Max, Self::Floor, Self::Ceil, Self::Round,
        Self::Pow, Self::Exp, Self::Ln, Self::Log10, Self::Hypot, Self::Clamp, Self::If,
    ];

    pub fn name(self) -> &'static str {
        use Function::*;
        match self {
            Sin => "sin",
            Cos => "cos",
            Tan => "tan",
            Asin => "asin",
            Acos => "acos",
            Atan => "atan",
            Atan2 => "atan2",
            Sqrt => "sqrt",
            Abs => "abs",
            Min => "min",
            Max => "max",
            Floor => "floor",
            Ceil => "ceil",
            Round => "round",
            Pow => "pow",
            Exp => "exp",
            Ln => "ln",
            Log10 => "log10",
            Hypot => "hypot",
            Clamp => "clamp",
            If => "if",
        }
    }

    pub fn from_name(s: &str) -> Option<Function> {
        Self::ALL.into_iter().find(|f| f.name() == s)
    }

    /// (min, max) argument count; `None` max = variadic.
    pub fn arity(self) -> (usize, Option<usize>) {
        use Function::*;
        match self {
            Min | Max => (1, None),
            Atan2 | Pow | Hypot => (2, Some(2)),
            Clamp | If => (3, Some(3)),
            _ => (1, Some(1)),
        }
    }

    pub(crate) fn check_arity(self, n: usize, span: Span) -> Result<(), ExprError> {
        let (lo, hi) = self.arity();
        if n >= lo && hi.is_none_or(|h| n <= h) {
            return Ok(());
        }
        let expected = match hi {
            None => format!("at least {lo}"),
            Some(h) if h == lo => lo.to_string(),
            Some(h) => format!("{lo} to {h}"),
        };
        Err(ExprError::new(ErrorKind::ArgCount { func: self.name().into(), expected, found: n }, span))
    }
}

fn bad_arg(f: Function, expected: &str, found: Dim, span: Span) -> ExprError {
    ExprError::new(ErrorKind::BadArgument { func: f.name().into(), expected: expected.into(), found }, span)
}

fn domain(msg: String, span: Span) -> ExprError {
    ExprError::new(ErrorKind::Domain(msg), span)
}

/// Angle in radians; unitless values are read in the default angle unit.
fn as_radians(f: Function, v: Value, units: DocUnits, span: Span) -> Result<f64, ExprError> {
    match v.dim {
        d if d == Dim::ANGLE => Ok(v.value),
        d if d.is_unitless() => Ok(units.angle.to_internal(v.value)),
        d => Err(bad_arg(f, "an angle", d, span)),
    }
}

fn unitless(f: Function, v: Value, span: Span) -> Result<f64, ExprError> {
    if v.dim.is_unitless() { Ok(v.value) } else { Err(bad_arg(f, "a unitless number", v.dim, span)) }
}

/// Inverse-trig input in [-1, 1] (tiny overshoot from rounding is clamped).
fn unit_interval(f: Function, v: Value, span: Span) -> Result<f64, ExprError> {
    let x = unitless(f, v, span)?;
    if x.abs() > 1.0 + 1e-12 {
        return Err(domain(format!("{}() needs a value between -1 and 1, got {x}", f.name()), span));
    }
    Ok(x.clamp(-1.0, 1.0))
}

/// Round in the document's display unit (so `floor(1.5in)` floors inches, not mm).
fn round_with(v: Value, units: DocUnits, op: fn(f64) -> f64) -> Value {
    let k = default_factor(v.dim, units);
    v.with(op(v.value / k) * k)
}

/// Apply a (non-lazy) function to evaluated arguments.
pub(crate) fn apply(f: Function, mut a: Vec<Value>, units: DocUnits, span: Span) -> Result<Value, ExprError> {
    use Function::*;
    let bare = all_bare(&a);
    let num = |x: f64| Value { value: x, dim: Dim::UNITLESS, bare };
    Ok(match f {
        Sin => num(as_radians(f, a[0], units, span)?.sin()),
        Cos => num(as_radians(f, a[0], units, span)?.cos()),
        Tan => num(as_radians(f, a[0], units, span)?.tan()),
        Asin => Value::new(unit_interval(f, a[0], span)?.asin(), Dim::ANGLE),
        Acos => Value::new(unit_interval(f, a[0], span)?.acos(), Dim::ANGLE),
        Atan => Value::new(unitless(f, a[0], span)?.atan(), Dim::ANGLE),
        Atan2 => {
            unify(&mut a, units, "compare", span)?;
            Value::new(a[0].value.atan2(a[1].value), Dim::ANGLE)
        }
        Sqrt => {
            let dim = a[0].dim.sqrt().ok_or_else(|| bad_arg(f, "a unitless value or area", a[0].dim, span))?;
            if a[0].value < 0.0 {
                return Err(domain(format!("sqrt() of a negative number ({})", a[0].value), span));
            }
            Value { value: a[0].value.sqrt(), dim, bare }
        }
        Abs => a[0].with(a[0].value.abs()),
        Floor => round_with(a[0], units, f64::floor),
        Ceil => round_with(a[0], units, f64::ceil),
        Round => round_with(a[0], units, f64::round),
        Min | Max => {
            unify(&mut a, units, "compare", span)?;
            let pick = |x: Value, y: Value| if (f == Min) == (y.value < x.value) { y } else { x };
            let best = a.iter().copied().reduce(pick).expect("arity >= 1");
            Value { bare, ..best }
        }
        Pow => power(a[0], a[1], span)?,
        Exp => num(unitless(f, a[0], span)?.exp()),
        Ln | Log10 => {
            let x = unitless(f, a[0], span)?;
            if x <= 0.0 {
                return Err(domain(format!("{}() needs a positive number, got {x}", f.name()), span));
            }
            num(if f == Ln { x.ln() } else { x.log10() })
        }
        Hypot => {
            let dim = unify(&mut a, units, "combine", span)?;
            Value { value: a[0].value.hypot(a[1].value), dim, bare }
        }
        Clamp => {
            let dim = unify(&mut a, units, "compare", span)?;
            let (x, lo, hi) = (a[0].value, a[1].value, a[2].value);
            if !x.is_finite() || !lo.is_finite() || !hi.is_finite() {
                return Err(ExprError::new(ErrorKind::NotFinite, span));
            }
            if lo > hi {
                return Err(domain("clamp() lower bound is greater than upper bound".into(), span));
            }
            Value { value: x.clamp(lo, hi), dim, bare }
        }
        If => unreachable!("if() is evaluated lazily"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_roundtrip() {
        for f in Function::ALL {
            assert_eq!(Function::from_name(f.name()), Some(f));
        }
        assert_eq!(Function::from_name("nope"), None);
    }

    #[test]
    fn arity_messages() {
        let e = Function::Min.check_arity(0, Span::default()).unwrap_err();
        assert_eq!(e.message(), "min() takes at least 1 argument(s) but 0 were given");
        assert!(Function::Max.check_arity(5, Span::default()).is_ok());
    }

    #[test]
    fn nan_and_forward_cycles_rejected() {
        use crate::context::EvalContext;
        use crate::eval::evaluate_quantity;
        use crate::table::VariableTable;

        let ctx = EvalContext::default();
        assert!(evaluate_quantity("clamp(5, (-1)^0.5, 10)", &ctx).is_err());
        assert!(evaluate_quantity("if((-1)^0.5, 1, 2)", &ctx).is_err());
        assert!(evaluate_quantity("min(5, (-1)^0.5)", &ctx).is_err());
        assert!(evaluate_quantity("1e309 == 1e309", &ctx).is_err());
        assert_eq!(Dim::LENGTH.pow(f64::NAN), None);

        // Forward-reference cycle bypass in VariableTable::add and rename.
        let mut t = VariableTable::new();
        t.add("a", "#b + 1", None).unwrap();
        assert!(t.add("b", "#a + 1", None).is_err());
        t.add("c", "#a + 1", None).unwrap();
        assert!(t.rename("c", "b").is_err());
    }
}
