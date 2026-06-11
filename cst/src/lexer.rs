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
    #[regex(r"[A-Za-z_][A-Za-z_0-9]*")]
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
    /// Any byte the lexer didn't recognise. Produced by `lex()` from logos's
    /// `Err` arm so unrecognised input still appears in the CST verbatim.
    Unknown,

    // --- node kinds (never lexed) ---
    Root,
    Atom,
    BinExpr,
    ParenExpr,
    LetStmt,
    AssignStmt,
    Pattern,
    Block,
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
