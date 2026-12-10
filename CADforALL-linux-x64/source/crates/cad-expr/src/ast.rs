//! Abstract syntax tree.

use crate::error::Span;
use crate::functions::Function;
use crate::units::UnitDef;

/// A parsed expression node with its source span.
#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

/// A unit suffix with optional integer power (`mm^2`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitSuffix {
    pub unit: UnitDef,
    pub power: i8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Constant {
    Pi,
    E,
}

impl Constant {
    pub fn from_name(s: &str) -> Option<Constant> {
        match s {
            "pi" | "PI" | "Pi" | "π" => Some(Constant::Pi),
            "e" => Some(Constant::E),
            _ => None,
        }
    }
    pub fn value(self) -> f64 {
        match self {
            Constant::Pi => std::f64::consts::PI,
            Constant::E => std::f64::consts::E,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Plus,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
    And,
    Or,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    /// Number literal with optional unit suffix.
    Literal { value: f64, unit: Option<UnitSuffix> },
    Constant(Constant),
    /// Variable reference; `name` excludes any leading `#`.
    Variable { name: String, hashed: bool },
    Unary(UnaryOp, Box<Expr>),
    Binary(BinaryOp, Box<Expr>, Box<Expr>),
    /// `cond ? a : b`
    Ternary(Box<Expr>, Box<Expr>, Box<Expr>),
    Call(Function, Vec<Expr>),
    /// Parenthesised expression with a unit suffix: `(1+2)mm`.
    WithUnit(Box<Expr>, UnitSuffix),
}

impl Expr {
    pub fn new(kind: ExprKind, span: Span) -> Self {
        Expr { kind, span }
    }

    /// Visit every variable reference (name, written with `#`, span).
    pub fn visit_variables(&self, f: &mut dyn FnMut(&str, bool, Span)) {
        match &self.kind {
            ExprKind::Variable { name, hashed } => f(name, *hashed, self.span),
            ExprKind::Literal { .. } | ExprKind::Constant(_) => {}
            ExprKind::Unary(_, e) | ExprKind::WithUnit(e, _) => e.visit_variables(f),
            ExprKind::Binary(_, a, b) => {
                a.visit_variables(f);
                b.visit_variables(f);
            }
            ExprKind::Ternary(a, b, c) => {
                a.visit_variables(f);
                b.visit_variables(f);
                c.visit_variables(f);
            }
            ExprKind::Call(_, args) => args.iter().for_each(|a| a.visit_variables(f)),
        }
    }

    /// Distinct referenced variable names, in order of first appearance.
    pub fn variables(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        self.visit_variables(&mut |n, _, _| {
            if !out.iter().any(|o| o == n) {
                out.push(n.to_string());
            }
        });
        out
    }
}
