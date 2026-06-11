// @generated — run `cargo xtask codegen` to regenerate. Do not edit manually.

#![allow(dead_code)]

#[allow(unused_imports)]
use cstree::syntax::{ResolvedNode, ResolvedToken};
use crate::lexer::SK;

#[derive(Debug, Clone)]
pub struct Root(pub ResolvedNode<SK>);

impl Root {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::Root).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn stmts<'s>(&'s self) -> impl Iterator<Item = Stmt> + 's {
        self.0.children().filter_map(Stmt::cast)
    }
}

#[derive(Debug, Clone)]
pub enum Stmt {
    LetStmt(LetStmt),
    AssignStmt(AssignStmt),
    ExprStmt(ExprStmt),
    FnDef(FnDef),
    StructDef(StructDef),
    EnumDef(EnumDef),
    ReturnStmt(ReturnStmt),
    BreakStmt(BreakStmt),
    Block(Block),
}

impl Stmt {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        match node.kind() {
            SK::LetStmt => Some(Stmt::LetStmt(LetStmt(node.clone()))),
            SK::AssignStmt => Some(Stmt::AssignStmt(AssignStmt(node.clone()))),
            SK::ExprStmt => Some(Stmt::ExprStmt(ExprStmt(node.clone()))),
            SK::FnDef => Some(Stmt::FnDef(FnDef(node.clone()))),
            SK::StructDef => Some(Stmt::StructDef(StructDef(node.clone()))),
            SK::EnumDef => Some(Stmt::EnumDef(EnumDef(node.clone()))),
            SK::ReturnStmt => Some(Stmt::ReturnStmt(ReturnStmt(node.clone()))),
            SK::BreakStmt => Some(Stmt::BreakStmt(BreakStmt(node.clone()))),
            SK::Block => Some(Stmt::Block(Block(node.clone()))),
            _ => None,
        }
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> {
        match self {
            Stmt::LetStmt(n) => n.syntax(),
            Stmt::AssignStmt(n) => n.syntax(),
            Stmt::ExprStmt(n) => n.syntax(),
            Stmt::FnDef(n) => n.syntax(),
            Stmt::StructDef(n) => n.syntax(),
            Stmt::EnumDef(n) => n.syntax(),
            Stmt::ReturnStmt(n) => n.syntax(),
            Stmt::BreakStmt(n) => n.syntax(),
            Stmt::Block(n) => n.syntax(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct LetStmt(pub ResolvedNode<SK>);

impl LetStmt {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::LetStmt).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn pattern(&self) -> Option<Pattern> {
        self.0.children().find_map(Pattern::cast)
    }
    pub fn expr(&self) -> Option<Expr> {
        self.0.children().find_map(Expr::cast)
    }
}

#[derive(Debug, Clone)]
pub struct AssignStmt(pub ResolvedNode<SK>);

impl AssignStmt {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::AssignStmt).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn lhs(&self) -> Option<Expr> {
        self.0.children().find_map(Expr::cast)
    }
    pub fn op(&self) -> Option<AssignOp> {
        self.0.children_with_tokens()
            .filter_map(|e| e.into_token())
            .find_map(|t| AssignOp::cast(t.kind()))
    }
    pub fn rhs(&self) -> Option<Expr> {
        self.0.children().filter_map(Expr::cast).nth(1)
    }
}

#[derive(Debug, Clone)]
pub struct ExprStmt(pub ResolvedNode<SK>);

impl ExprStmt {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::ExprStmt).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn expr(&self) -> Option<Expr> {
        self.0.children().find_map(Expr::cast)
    }
}

#[derive(Debug, Clone)]
pub struct FnDef(pub ResolvedNode<SK>);

impl FnDef {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::FnDef).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn params(&self) -> Option<ParamList> {
        self.0.children().find_map(ParamList::cast)
    }
    pub fn return_type(&self) -> Option<TypeRef> {
        self.0.children().find_map(TypeRef::cast)
    }
    pub fn body(&self) -> Option<Block> {
        self.0.children().find_map(Block::cast)
    }
}

#[derive(Debug, Clone)]
pub struct StructDef(pub ResolvedNode<SK>);

impl StructDef {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::StructDef).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn fields<'s>(&'s self) -> impl Iterator<Item = FieldDef> + 's {
        self.0.children().filter_map(FieldDef::cast)
    }
}

#[derive(Debug, Clone)]
pub struct EnumDef(pub ResolvedNode<SK>);

impl EnumDef {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::EnumDef).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn variants<'s>(&'s self) -> impl Iterator<Item = Variant> + 's {
        self.0.children().filter_map(Variant::cast)
    }
}

#[derive(Debug, Clone)]
pub struct ReturnStmt(pub ResolvedNode<SK>);

impl ReturnStmt {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::ReturnStmt).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn expr(&self) -> Option<Expr> {
        self.0.children().find_map(Expr::cast)
    }
}

#[derive(Debug, Clone)]
pub struct BreakStmt(pub ResolvedNode<SK>);

impl BreakStmt {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::BreakStmt).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn expr(&self) -> Option<Expr> {
        self.0.children().find_map(Expr::cast)
    }
}

#[derive(Debug, Clone)]
pub struct Block(pub ResolvedNode<SK>);

impl Block {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::Block).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn stmts<'s>(&'s self) -> impl Iterator<Item = Stmt> + 's {
        self.0.children().filter_map(Stmt::cast)
    }
}

#[derive(Debug, Clone)]
pub enum Pattern {
    WildcardPat(WildcardPat),
    BindPat(BindPat),
    LitPat(LitPat),
    VariantPat(VariantPat),
    TuplePat(TuplePat),
}

impl Pattern {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        match node.kind() {
            SK::WildcardPat => Some(Pattern::WildcardPat(WildcardPat(node.clone()))),
            SK::BindPat => Some(Pattern::BindPat(BindPat(node.clone()))),
            SK::LitPat => Some(Pattern::LitPat(LitPat(node.clone()))),
            SK::VariantPat => Some(Pattern::VariantPat(VariantPat(node.clone()))),
            SK::TuplePat => Some(Pattern::TuplePat(TuplePat(node.clone()))),
            _ => None,
        }
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> {
        match self {
            Pattern::WildcardPat(n) => n.syntax(),
            Pattern::BindPat(n) => n.syntax(),
            Pattern::LitPat(n) => n.syntax(),
            Pattern::VariantPat(n) => n.syntax(),
            Pattern::TuplePat(n) => n.syntax(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Expr {
    Atom(Atom),
    BinExpr(BinExpr),
    UnaryExpr(UnaryExpr),
    ParenExpr(ParenExpr),
    CallExpr(CallExpr),
    FieldExpr(FieldExpr),
    MethodCallExpr(MethodCallExpr),
    IndexExpr(IndexExpr),
    IfExpr(IfExpr),
    WhileExpr(WhileExpr),
    ForExpr(ForExpr),
    LoopExpr(LoopExpr),
    MatchExpr(MatchExpr),
    StructInitExpr(StructInitExpr),
    Block(Block),
}

impl Expr {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        match node.kind() {
            SK::Atom => Some(Expr::Atom(Atom(node.clone()))),
            SK::BinExpr => Some(Expr::BinExpr(BinExpr(node.clone()))),
            SK::UnaryExpr => Some(Expr::UnaryExpr(UnaryExpr(node.clone()))),
            SK::ParenExpr => Some(Expr::ParenExpr(ParenExpr(node.clone()))),
            SK::CallExpr => Some(Expr::CallExpr(CallExpr(node.clone()))),
            SK::FieldExpr => Some(Expr::FieldExpr(FieldExpr(node.clone()))),
            SK::MethodCallExpr => Some(Expr::MethodCallExpr(MethodCallExpr(node.clone()))),
            SK::IndexExpr => Some(Expr::IndexExpr(IndexExpr(node.clone()))),
            SK::IfExpr => Some(Expr::IfExpr(IfExpr(node.clone()))),
            SK::WhileExpr => Some(Expr::WhileExpr(WhileExpr(node.clone()))),
            SK::ForExpr => Some(Expr::ForExpr(ForExpr(node.clone()))),
            SK::LoopExpr => Some(Expr::LoopExpr(LoopExpr(node.clone()))),
            SK::MatchExpr => Some(Expr::MatchExpr(MatchExpr(node.clone()))),
            SK::StructInitExpr => Some(Expr::StructInitExpr(StructInitExpr(node.clone()))),
            SK::Block => Some(Expr::Block(Block(node.clone()))),
            _ => None,
        }
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> {
        match self {
            Expr::Atom(n) => n.syntax(),
            Expr::BinExpr(n) => n.syntax(),
            Expr::UnaryExpr(n) => n.syntax(),
            Expr::ParenExpr(n) => n.syntax(),
            Expr::CallExpr(n) => n.syntax(),
            Expr::FieldExpr(n) => n.syntax(),
            Expr::MethodCallExpr(n) => n.syntax(),
            Expr::IndexExpr(n) => n.syntax(),
            Expr::IfExpr(n) => n.syntax(),
            Expr::WhileExpr(n) => n.syntax(),
            Expr::ForExpr(n) => n.syntax(),
            Expr::LoopExpr(n) => n.syntax(),
            Expr::MatchExpr(n) => n.syntax(),
            Expr::StructInitExpr(n) => n.syntax(),
            Expr::Block(n) => n.syntax(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssignOp(pub SK);

impl AssignOp {
    pub fn cast(kind: SK) -> Option<Self> {
        matches!(kind, SK::Equals | SK::AddEquals | SK::MinusEquals | SK::MultiplyEquals | SK::DivideEquals).then_some(Self(kind))
    }
    pub fn kind(self) -> SK { self.0 }
}

#[derive(Debug, Clone)]
pub struct ParamList(pub ResolvedNode<SK>);

impl ParamList {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::ParamList).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn params<'s>(&'s self) -> impl Iterator<Item = Param> + 's {
        self.0.children().filter_map(Param::cast)
    }
}

#[derive(Debug, Clone)]
pub struct TypeRef(pub ResolvedNode<SK>);

impl TypeRef {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::TypeRef).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn args<'s>(&'s self) -> impl Iterator<Item = TypeArg> + 's {
        self.0.children().filter_map(TypeArg::cast)
    }
}

#[derive(Debug, Clone)]
pub struct Param(pub ResolvedNode<SK>);

impl Param {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::Param).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn type_ref(&self) -> Option<TypeRef> {
        self.0.children().find_map(TypeRef::cast)
    }
}

#[derive(Debug, Clone)]
pub struct FieldDef(pub ResolvedNode<SK>);

impl FieldDef {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::FieldDef).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn type_ref(&self) -> Option<TypeRef> {
        self.0.children().find_map(TypeRef::cast)
    }
}

#[derive(Debug, Clone)]
pub struct Variant(pub ResolvedNode<SK>);

impl Variant {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::Variant).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn fields<'s>(&'s self) -> impl Iterator<Item = FieldDef> + 's {
        self.0.children().filter_map(FieldDef::cast)
    }
}

#[derive(Debug, Clone)]
pub struct Atom(pub ResolvedNode<SK>);

impl Atom {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::Atom).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
}

#[derive(Debug, Clone)]
pub struct BinExpr(pub ResolvedNode<SK>);

impl BinExpr {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::BinExpr).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn lhs(&self) -> Option<Expr> {
        self.0.children().find_map(Expr::cast)
    }
    pub fn op(&self) -> Option<BinOp> {
        self.0.children_with_tokens()
            .filter_map(|e| e.into_token())
            .find_map(|t| BinOp::cast(t.kind()))
    }
    pub fn rhs(&self) -> Option<Expr> {
        self.0.children().filter_map(Expr::cast).nth(1)
    }
}

#[derive(Debug, Clone)]
pub struct UnaryExpr(pub ResolvedNode<SK>);

impl UnaryExpr {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::UnaryExpr).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn op(&self) -> Option<UnaryOp> {
        self.0.children_with_tokens()
            .filter_map(|e| e.into_token())
            .find_map(|t| UnaryOp::cast(t.kind()))
    }
    pub fn expr(&self) -> Option<Expr> {
        self.0.children().find_map(Expr::cast)
    }
}

#[derive(Debug, Clone)]
pub struct ParenExpr(pub ResolvedNode<SK>);

impl ParenExpr {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::ParenExpr).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn expr(&self) -> Option<Expr> {
        self.0.children().find_map(Expr::cast)
    }
}

#[derive(Debug, Clone)]
pub struct CallExpr(pub ResolvedNode<SK>);

impl CallExpr {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::CallExpr).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn callee(&self) -> Option<Expr> {
        self.0.children().find_map(Expr::cast)
    }
    pub fn args(&self) -> Option<ArgList> {
        self.0.children().find_map(ArgList::cast)
    }
}

#[derive(Debug, Clone)]
pub struct FieldExpr(pub ResolvedNode<SK>);

impl FieldExpr {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::FieldExpr).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn receiver(&self) -> Option<Expr> {
        self.0.children().find_map(Expr::cast)
    }
}

#[derive(Debug, Clone)]
pub struct MethodCallExpr(pub ResolvedNode<SK>);

impl MethodCallExpr {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::MethodCallExpr).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn receiver(&self) -> Option<Expr> {
        self.0.children().find_map(Expr::cast)
    }
    pub fn args(&self) -> Option<ArgList> {
        self.0.children().find_map(ArgList::cast)
    }
}

#[derive(Debug, Clone)]
pub struct IndexExpr(pub ResolvedNode<SK>);

impl IndexExpr {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::IndexExpr).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn receiver(&self) -> Option<Expr> {
        self.0.children().find_map(Expr::cast)
    }
    pub fn index(&self) -> Option<Expr> {
        self.0.children().filter_map(Expr::cast).nth(1)
    }
}

#[derive(Debug, Clone)]
pub struct IfExpr(pub ResolvedNode<SK>);

impl IfExpr {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::IfExpr).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn condition(&self) -> Option<Expr> {
        self.0.children().find_map(Expr::cast)
    }
    pub fn then_branch(&self) -> Option<Block> {
        self.0.children().find_map(Block::cast)
    }
    pub fn else_branch(&self) -> Option<Block> {
        self.0.children().filter_map(Block::cast).nth(1)
    }
}

#[derive(Debug, Clone)]
pub struct WhileExpr(pub ResolvedNode<SK>);

impl WhileExpr {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::WhileExpr).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn condition(&self) -> Option<Expr> {
        self.0.children().find_map(Expr::cast)
    }
    pub fn body(&self) -> Option<Block> {
        self.0.children().find_map(Block::cast)
    }
}

#[derive(Debug, Clone)]
pub struct ForExpr(pub ResolvedNode<SK>);

impl ForExpr {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::ForExpr).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn pattern(&self) -> Option<Pattern> {
        self.0.children().find_map(Pattern::cast)
    }
    pub fn target(&self) -> Option<Expr> {
        self.0.children().find_map(Expr::cast)
    }
    pub fn body(&self) -> Option<Block> {
        self.0.children().find_map(Block::cast)
    }
}

#[derive(Debug, Clone)]
pub struct LoopExpr(pub ResolvedNode<SK>);

impl LoopExpr {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::LoopExpr).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn body(&self) -> Option<Block> {
        self.0.children().find_map(Block::cast)
    }
}

#[derive(Debug, Clone)]
pub struct MatchExpr(pub ResolvedNode<SK>);

impl MatchExpr {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::MatchExpr).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn scrutinee(&self) -> Option<Expr> {
        self.0.children().find_map(Expr::cast)
    }
    pub fn arms<'s>(&'s self) -> impl Iterator<Item = MatchArm> + 's {
        self.0.children().filter_map(MatchArm::cast)
    }
}

#[derive(Debug, Clone)]
pub struct StructInitExpr(pub ResolvedNode<SK>);

impl StructInitExpr {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::StructInitExpr).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn fields<'s>(&'s self) -> impl Iterator<Item = FieldInit> + 's {
        self.0.children().filter_map(FieldInit::cast)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BinOp(pub SK);

impl BinOp {
    pub fn cast(kind: SK) -> Option<Self> {
        matches!(kind, SK::Plus | SK::Minus | SK::Multiply | SK::Divide | SK::LessThan | SK::LessThanOrEqual | SK::GreaterThan | SK::GreaterThanOrEqual | SK::BoolEquals | SK::NotEquals).then_some(Self(kind))
    }
    pub fn kind(self) -> SK { self.0 }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnaryOp(pub SK);

impl UnaryOp {
    pub fn cast(kind: SK) -> Option<Self> {
        matches!(kind, SK::Minus | SK::Bang).then_some(Self(kind))
    }
    pub fn kind(self) -> SK { self.0 }
}

#[derive(Debug, Clone)]
pub struct ArgList(pub ResolvedNode<SK>);

impl ArgList {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::ArgList).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn args<'s>(&'s self) -> impl Iterator<Item = Expr> + 's {
        self.0.children().filter_map(Expr::cast)
    }
}

#[derive(Debug, Clone)]
pub struct MatchArm(pub ResolvedNode<SK>);

impl MatchArm {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::MatchArm).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn pattern(&self) -> Option<Pattern> {
        self.0.children().find_map(Pattern::cast)
    }
    pub fn body(&self) -> Option<Expr> {
        self.0.children().find_map(Expr::cast)
    }
}

#[derive(Debug, Clone)]
pub struct FieldInit(pub ResolvedNode<SK>);

impl FieldInit {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::FieldInit).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn expr(&self) -> Option<Expr> {
        self.0.children().find_map(Expr::cast)
    }
}

#[derive(Debug, Clone)]
pub struct WildcardPat(pub ResolvedNode<SK>);

impl WildcardPat {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::WildcardPat).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
}

#[derive(Debug, Clone)]
pub struct BindPat(pub ResolvedNode<SK>);

impl BindPat {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::BindPat).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
}

#[derive(Debug, Clone)]
pub struct LitPat(pub ResolvedNode<SK>);

impl LitPat {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::LitPat).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
}

#[derive(Debug, Clone)]
pub struct VariantPat(pub ResolvedNode<SK>);

impl VariantPat {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::VariantPat).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn fields<'s>(&'s self) -> impl Iterator<Item = FieldPat> + 's {
        self.0.children().filter_map(FieldPat::cast)
    }
}

#[derive(Debug, Clone)]
pub struct TuplePat(pub ResolvedNode<SK>);

impl TuplePat {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::TuplePat).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn pats<'s>(&'s self) -> impl Iterator<Item = Pattern> + 's {
        self.0.children().filter_map(Pattern::cast)
    }
}

#[derive(Debug, Clone)]
pub struct FieldPat(pub ResolvedNode<SK>);

impl FieldPat {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::FieldPat).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
    pub fn pattern(&self) -> Option<Pattern> {
        self.0.children().find_map(Pattern::cast)
    }
}

#[derive(Debug, Clone)]
pub struct TypeArg(pub ResolvedNode<SK>);

impl TypeArg {
    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {
        (node.kind() == SK::TypeArg).then_some(Self(node.clone()))
    }
    pub fn syntax(&self) -> &ResolvedNode<SK> { &self.0 }
}

