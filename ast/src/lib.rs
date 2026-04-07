pub use ordered_float::OrderedFloat;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Eq, Clone, Copy, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum BinaryOperator {
    Subtract,
    Add,
    Multiply,
    Divide,
    LessThan,
    LessThanOrEqual,
    GreaterThan,
    GreaterThanOrEqual,
    Equals,
    NotEquals,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum UnaryOperator {
    Negate,
    Invert,
}

/// LValue - represents a place in memory that can be assigned to
#[derive(Debug, PartialEq, Eq, Clone, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum LValue {
    /// Simple identifier: `x = 5`
    Ident(String),
    /// Field access: `obj.x = 5`
    Field { receiver: Box<Expr>, field: String },
    /// Index access: `arr[0] = 5` (for future array support)
    Index {
        receiver: Box<Expr>,
        index: Box<Expr>,
    },
}

/// Pattern - for pattern matching and destructuring
#[derive(Debug, PartialEq, Eq, Clone, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Pattern {
    /// Wildcard pattern: `_`
    Wildcard,
    /// Bind to identifier: `x`
    Ident(String),
    /// Match a literal value: `1`, `true`
    LiteralInt(isize),
    LiteralBool(bool),
    /// Tuple destructuring: `(a, b, c)`
    Tuple(Vec<Pattern>),
    /// Struct destructuring: `Point { x, y }`
    Struct {
        name: String,
        fields: Vec<(String, Pattern)>,
    },
}

#[derive(Debug, PartialEq, Eq, Clone, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Expr {
    While {
        condition: Box<Expr>,
        body: Vec<Stmt>,
    },
    FieldAccess {
        reciever: Box<Expr>,
        accessor: String,
    },
    MethodCall {
        reciever: Box<Expr>,
        method: String,
        args: Vec<Expr>,
    },
    Call(Box<Expr>, Vec<Expr>),
    Loop(Vec<Stmt>),
    Block(Vec<Stmt>),
    Ident(String),
    Integer(isize),
    Float(OrderedFloat<f64>),
    Bool(bool),
    IndexAccess {
        reciever: Box<Expr>,
        expr: Box<Expr>,
    },
    StructInit {
        name: String,
        members: Vec<MemberInit>,
    },

    If {
        condition: Box<Expr>,
        then_branch: Vec<Stmt>,
        else_branch: Option<Vec<Stmt>>,
    },
    Unary {
        a: Box<Expr>,
        operator: UnaryOperator,
    },
    Binary {
        a: Box<Expr>,
        b: Box<Expr>,
        operator: BinaryOperator,
    },
}

#[derive(Debug, PartialEq, Eq, Clone, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct MemberDefinition {
    pub name: String,
    pub r#type: String,
}

#[derive(Debug, PartialEq, Eq, Clone, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct MemberInit {
    pub name: String,
    pub expr: Expr,
}

/// Function argument with optional type annotation
#[derive(Debug, PartialEq, Eq, Clone, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct FunctionArg {
    pub name: String,
    pub type_annotation: Option<String>,
}

impl FunctionArg {
    pub fn new(name: String) -> Self {
        FunctionArg {
            name,
            type_annotation: None,
        }
    }

    pub fn with_type(name: String, type_annotation: String) -> Self {
        FunctionArg {
            name,
            type_annotation: Some(type_annotation),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Stmt {
    Expr(Expr),
    Break {
        binding: Option<Expr>,
    },
    Return(Expr),
    FunctionDefinition {
        name: String,
        args: Vec<FunctionArg>,
        return_type: Option<String>,
        body: Vec<Stmt>,
    },
    StructDefinition {
        name: String,
        /// Pair of member
        members: Vec<MemberDefinition>,
    },
    /// Assignment or let binding
    /// - `let x = 5` → declaration: true, target: LValue::Ident
    /// - `x = 5` → declaration: false, target: LValue::Ident
    /// - `obj.field = 10` → declaration: false, target: LValue::Field
    /// - `let (a, b) = pair` → declaration: true, target: Pattern::Tuple
    /// - `(a, b) = pair` → declaration: false, target: Pattern::Tuple
    Assignment {
        target: AssignmentTarget,
        rhs: Expr,
        declaration: bool,
    },
}

/// AssignmentTarget - can be either a place expression or a pattern
/// Following Rust 1.59+: assignments/let accept both `obj.field = 5` and `(x, y) = pair`
#[derive(Debug, PartialEq, Eq, Clone, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum AssignmentTarget {
    /// Place expression: `x`, `obj.field`, `arr[0]`
    LValue(LValue),
    /// Pattern for destructuring: `(a, b)`, `Point { x, y }`
    Pattern(Pattern),
}

impl LValue {
    pub fn ident(name: impl Into<String>) -> Self {
        LValue::Ident(name.into())
    }

    pub fn field(receiver: Expr, field: impl Into<String>) -> Self {
        LValue::Field {
            receiver: Box::new(receiver),
            field: field.into(),
        }
    }

    pub fn index(receiver: Expr, index: Expr) -> Self {
        LValue::Index {
            receiver: Box::new(receiver),
            index: Box::new(index),
        }
    }

    /// Convert LValue to Expr (useful for compound assignments like `x += 1`)
    pub fn to_expr(&self) -> Expr {
        match self {
            LValue::Ident(name) => Expr::Ident(name.clone()),
            LValue::Field { receiver, field } => Expr::FieldAccess {
                reciever: receiver.clone(),
                accessor: field.clone(),
            },
            LValue::Index { receiver, index } => {
                // Future: when Index expressions are supported
                unimplemented!(
                    "Index expressions not yet supported {:?}, {:?}",
                    receiver,
                    index
                )
            }
        }
    }
}

impl Expr {
    pub fn binary(a: Expr, b: Expr, operator: BinaryOperator) -> Self {
        Self::Binary {
            a: Box::new(a),
            b: Box::new(b),
            operator,
        }
    }

    pub fn unary(a: Expr, operator: UnaryOperator) -> Self {
        Self::Unary {
            a: Box::new(a),
            operator,
        }
    }
}
