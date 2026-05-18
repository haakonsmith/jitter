use std::ops::{Deref, DerefMut, Range};

pub use ordered_float::OrderedFloat;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

pub type Span = Range<usize>;

#[derive(Debug, PartialEq, Eq, Clone, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Spanned<T> {
    pub node: T,
    pub span: Span,
}

impl<T> Spanned<T> {
    pub fn new(node: T, span: Span) -> Self {
        Self { node, span }
    }

    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Spanned<U> {
        Spanned {
            node: f(self.node),
            span: self.span,
        }
    }
}

impl<T> Deref for Spanned<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.node
    }
}

impl<T> DerefMut for Spanned<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.node
    }
}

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
    Field {
        receiver: Box<Spanned<Expr>>,
        field: String,
    },
    /// Index access: `arr[i]`
    Index {
        receiver: Box<Spanned<Expr>>,
        index: Box<Spanned<Expr>>,
    },
    /// Tuple destructuring: `(a, b, c)`
    Tuple(Vec<Spanned<Place>>),
    /// Struct destructuring: `Point { x, y }`
    Struct {
        name: String,
        fields: Vec<(String, Spanned<Place>)>,
    },
}

#[derive(Debug, PartialEq, Eq, Clone, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Expr {
    While {
        condition: Box<Spanned<Expr>>,
        body: Vec<Spanned<Stmt>>,
    },
    For {
        place: Spanned<Place>,
        target: Box<Spanned<Expr>>,
        body: Vec<Spanned<Stmt>>,
    },
    FieldAccess {
        reciever: Box<Spanned<Expr>>,
        accessor: String,
    },
    MethodCall {
        reciever: Box<Spanned<Expr>>,
        method: String,
        args: Vec<Spanned<Expr>>,
    },
    Call(Box<Spanned<Expr>>, Vec<Spanned<Expr>>),
    Loop(Vec<Spanned<Stmt>>),
    Block(Vec<Spanned<Stmt>>),
    Ident(String),
    Integer(isize),
    Float(OrderedFloat<f64>),
    Bool(bool),
    IndexAccess {
        reciever: Box<Spanned<Expr>>,
        expr: Box<Spanned<Expr>>,
    },
    StructInit {
        name: String,
        members: Vec<MemberInit>,
    },

    If {
        condition: Box<Spanned<Expr>>,
        then_branch: Vec<Spanned<Stmt>>,
        else_branch: Option<Vec<Spanned<Stmt>>>,
    },
    Unary {
        a: Box<Spanned<Expr>>,
        operator: UnaryOperator,
    },
    Binary {
        a: Box<Spanned<Expr>>,
        b: Box<Spanned<Expr>>,
        operator: BinaryOperator,
    },
    /// Postfix `value.match { pat => body, ... }` — scrutinee is the receiver of `.match`.
    Match {
        scrutinee: Box<Spanned<Expr>>,
        arms: Vec<MatchArm>,
    },
    /// Placeholder produced by parser error recovery so downstream passes can keep going.
    Error,
}

/// Literal value usable inside a pattern. A subset of `Expr`'s leaf literals — no `Ident`
/// (those are bind/wildcard) and no nested expressions.
#[derive(Debug, PartialEq, Eq, Clone, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Lit {
    Integer(isize),
    Float(OrderedFloat<f64>),
    Bool(bool),
}

/// Pattern for a `match` arm. Recursive — variant patterns can nest sub-patterns inside their fields.
#[derive(Debug, PartialEq, Eq, Clone, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Pattern {
    /// `_` — matches anything, binds nothing.
    Wildcard,
    /// Bare identifier — always matches, binds the value to this name.
    Bind(String),
    /// Integer / float / bool literal — matches by value equality.
    Literal(Lit),
    /// `Name { field: pat, ... }` — matches an object whose `name` is `Name` and whose
    /// listed fields each match their sub-pattern. Field shorthand `{ x }` desugars to `{ x: x }`.
    Variant {
        name: String,
        fields: Vec<(String, Spanned<Pattern>)>,
    },
}

#[derive(Debug, PartialEq, Eq, Clone, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct MatchArm {
    pub pattern: Spanned<Pattern>,
    pub body: Spanned<Expr>,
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
    pub expr: Spanned<Expr>,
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
    Expr(Spanned<Expr>),
    Break {
        binding: Option<Spanned<Expr>>,
    },
    SumDefinition {
        name: String,
        members: Vec<SumMember>,
    },
    Return(Spanned<Expr>),
    FunctionDefinition {
        name: String,
        args: Vec<FunctionArg>,
        return_type: Option<String>,
        body: Vec<Spanned<Stmt>>,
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
        target: Spanned<Place>,
        rhs: Spanned<Expr>,
        declaration: bool,
    },
    /// Placeholder produced by parser error recovery.
    Error,
}

impl Place {
    /// Convert Place to Expr (useful for compound assignments like `x += 1`).
    /// Returns the resulting Expr so the caller can attach an appropriate span.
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
