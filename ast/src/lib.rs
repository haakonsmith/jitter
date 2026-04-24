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

/// Place - a location where a value can be stored.
///
/// In declarations (`let`), creates new bindings.
/// In assignments, navigates to existing locations.
///
/// Some variants are only valid in certain contexts:
/// - `Field`, `Index` — only in assignments (not declarations)
/// - `Wildcard` — only in declarations (discards the value)
/// - `Tuple`, `Struct` — destructuring (valid in both)
/// - `Ident` — valid in both
#[derive(Debug, PartialEq, Eq, Clone, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Place {
    /// Bind or assign to identifier: `x`
    Ident(String),
    /// Discard: `_`
    Wildcard,
    /// Field access: `obj.field`
    Field { receiver: Box<Expr>, field: String },
    /// Index access: `arr[i]`
    Index {
        receiver: Box<Expr>,
        index: Box<Expr>,
    },
    /// Tuple destructuring: `(a, b, c)`
    Tuple(Vec<Place>),
    /// Struct destructuring: `Point { x, y }`
    Struct {
        name: String,
        fields: Vec<(String, Place)>,
    },
}

#[derive(Debug, PartialEq, Eq, Clone, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Expr {
    While {
        condition: Box<Expr>,
        body: Vec<Stmt>,
    },
    For {
        place: Place,
        target: Box<Expr>,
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
pub struct SumMember {
    pub name: String,
    pub members: Vec<MemberDefinition>,
}

#[derive(Debug, PartialEq, Eq, Clone, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Stmt {
    Expr(Expr),
    Break {
        binding: Option<Expr>,
    },
    SumDefinition {
        name: String,
        members: Vec<SumMember>,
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
    /// - `let x = 5` → declaration: true
    /// - `x = 5` → declaration: false
    /// - `obj.field = 10` → declaration: false
    /// - `let (a, b) = pair` → declaration: true
    Assignment {
        target: Place,
        rhs: Expr,
        declaration: bool,
    },
}

impl Place {
    pub fn ident(name: impl Into<String>) -> Self {
        Place::Ident(name.into())
    }

    pub fn field(receiver: Expr, field: impl Into<String>) -> Self {
        Place::Field {
            receiver: Box::new(receiver),
            field: field.into(),
        }
    }

    pub fn index(receiver: Expr, index: Expr) -> Self {
        Place::Index {
            receiver: Box::new(receiver),
            index: Box::new(index),
        }
    }

    /// Convert Place to Expr (useful for compound assignments like `x += 1`)
    pub fn to_expr(&self) -> Option<Expr> {
        match self {
            Place::Ident(name) => Some(Expr::Ident(name.clone())),
            Place::Field { receiver, field } => Some(Expr::FieldAccess {
                reciever: receiver.clone(),
                accessor: field.clone(),
            }),
            Place::Index { receiver, index } => Some(Expr::IndexAccess {
                reciever: receiver.clone(),
                expr: index.clone(),
            }),
            Place::Wildcard | Place::Tuple(_) | Place::Struct { .. } => None,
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
