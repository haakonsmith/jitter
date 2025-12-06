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
        args: Vec<String>,
        body: Vec<Stmt>,
    },
    StructDefinition {
        name: String,
        /// Pair of member
        members: Vec<MemberDefinition>,
    },
    Assignment {
        lhs: String,
        rhs: Expr,
        declaration: bool,
    },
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
