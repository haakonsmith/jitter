//! Lexer + unified syntax kinds.

use std::ops::Range;

use logos::Logos;

/// Single enum carrying both lexer tokens and CST node kinds.
/// `logos` derives the lexer on token variants; node variants have no
/// `#[token]`/`#[regex]` and are never produced by the lexer.
#[derive(Logos, Debug, Clone, Copy, PartialEq, Eq, Hash, cstree::Syntax)]
#[repr(u32)]
pub enum SyntaxKind {
    // --- token kinds ---
    #[regex(r"[ \t\n\r]+")]
    Whitespace,
    #[regex(r"//[^\n]*", allow_greedy = true)]
    Comment,
    #[regex(r"[0-9]+")]
    Number,
    // Bare `_` is excluded here so `#[token("_")] Underscore` wins unambiguously.
    #[regex(r"[A-Za-z_][A-Za-z_0-9]+|[A-Za-z][A-Za-z_0-9]*")]
    Ident,
    #[token("+")]
    #[static_text("+")]
    Plus,
    #[token("-")]
    #[static_text("-")]
    Minus,
    #[token("(")]
    #[static_text("(")]
    LParen,
    #[token(")")]
    #[static_text(")")]
    RParen,
    #[token("let")]
    #[static_text("let")]
    Let,
    #[token("=")]
    #[static_text("=")]
    Equals,

    #[static_text("+=")]
    #[token("+=")]
    AddEquals,
    #[static_text("-=")]
    #[token("-=")]
    MinusEquals,
    #[static_text(".")]
    #[token(".")]
    Dot,
    #[static_text("/=")]
    #[token("/=")]
    DivideEquals,
    #[static_text("*=")]
    #[token("*=")]
    MultiplyEquals,

    #[static_text("->")]
    #[token("->")]
    Arrow,
    #[static_text("/")]
    #[token("/")]
    Divide,
    #[static_text("*")]
    #[token("*")]
    Multiply,
    #[static_text("enum")]
    #[token("enum")]
    Enum,
    #[static_text("match")]
    #[token("match")]
    Match,
    #[static_text("=>")]
    #[token("=>")]
    FatArrow,
    #[static_text("}")]
    #[token("}")]
    RBrace,
    #[static_text("{")]
    #[token("{")]
    LBrace,

    #[static_text("!")]
    #[token("!")]
    Bang,

    #[static_text("true")]
    #[token("true")]
    True,
    #[static_text("false")]
    #[token("false")]
    False,

    #[static_text(",")]
    #[token(",")]
    Comma,

    #[static_text("<")]
    #[token("<")]
    LessThan,
    #[static_text(">")]
    #[token(">")]
    GreaterThan,
    #[static_text("<=")]
    #[token("<=")]
    LessThanOrEqual,
    #[static_text(">=")]
    #[token(">=")]
    GreaterThanOrEqual,
    #[static_text("==")]
    #[token("==")]
    BoolEquals,
    #[static_text("!=")]
    #[token("!=")]
    NotEquals,
    #[static_text(";")]
    #[token(";")]
    Semicolon,
    #[static_text("[")]
    #[token("[")]
    LBracket,
    #[static_text("]")]
    #[token("]")]
    RBracket,
    #[static_text(":")]
    #[token(":")]
    Colon,

    // --- keywords ---
    #[static_text("fn")]
    #[token("fn")]
    Fn,
    #[static_text("if")]
    #[token("if")]
    If,
    #[static_text("else")]
    #[token("else")]
    Else,
    #[static_text("while")]
    #[token("while")]
    While,
    #[static_text("for")]
    #[token("for")]
    For,
    #[static_text("in")]
    #[token("in")]
    In,
    #[static_text("loop")]
    #[token("loop")]
    Loop,
    #[static_text("return")]
    #[token("return")]
    Return,
    #[static_text("break")]
    #[token("break")]
    Break,
    #[static_text("struct")]
    #[token("struct")]
    Struct,
    /// `_` wildcard — matched before `Ident` so bare `_` is unambiguous.
    #[static_text("_")]
    #[token("_")]
    Underscore,

    /// Any byte the lexer didn't recognise. Produced by `lex()` from logos's
    /// `Err` arm so unrecognised input still appears in the CST verbatim.
    Unknown,

    // --- node kinds (never lexed) ---
    Root,
    // Statements
    Atom,
    ExprStmt,
    LetStmt,
    AssignStmt,
    ReturnStmt,
    BreakStmt,
    // Expressions
    BinExpr,
    UnaryExpr,
    ParenExpr,
    CallExpr,
    FieldExpr,
    MethodCallExpr,
    IndexExpr,
    IfExpr,
    WhileExpr,
    ForExpr,
    LoopExpr,
    MatchExpr,
    StructInitExpr,
    Block,
    ArgList,
    MatchArm,
    FieldInit,
    // Definitions
    FnDef,
    ParamList,
    Param,
    StructDef,
    FieldDef,
    EnumDef,
    Variant,
    // Patterns
    Pattern,
    WildcardPat,
    BindPat,
    LitPat,
    VariantPat,
    TuplePat,
    FieldPat,
    // Types
    TypeRef,
    TypeArg,
    /// Wraps a damaged region of the input. May be empty (zero-width) when the
    /// error is a missing token rather than an unexpected one.
    Error,
}

pub use SyntaxKind as SK;

pub type LexToken<'src> = (SK, &'src str, Range<usize>);

pub fn lex(src: &str) -> impl Iterator<Item = LexToken<'_>> {
    SK::lexer(src).spanned().map(|(res, sp)| {
        let k = res.unwrap_or(SK::Unknown);
        (k, &src[sp.clone()], sp)
    })
}
