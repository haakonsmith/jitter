use std::fmt::Display;

pub use logos::Logos;
use logos::Span;

#[derive(Logos, Debug, PartialEq, Clone)]
#[logos(skip r"[ \t\n\f]+")] // Ignore this regex pattern between tokens
pub enum Token<'a> {
    // Tokens can be literal strings, of any length.
    #[token("+=")]
    AddEquals,
    #[token("-=")]
    MinusEquals,
    #[token(".")]
    Dot,
    #[token("/=")]
    DivideEquals,
    #[token("*=")]
    MultiplyEquals,
    #[token("=")]
    Equals,
    #[token("->")]
    Arrow,
    #[token("+")]
    Plus,
    #[token("-")]
    Minus,
    #[token("/")]
    Divide,
    #[token("*")]
    Multiply,
    #[token("enum")]
    Enum,
    #[token("match")]
    Match,
    #[token("=>")]
    FatArrow,

    #[token("!")]
    Bang,

    #[token("true")]
    True,
    #[token("false")]
    False,

    #[token(",")]
    Comma,

    #[token("<")]
    LessThan,
    #[token(">")]
    GreaterThan,
    #[token("<=")]
    LessThanOrEqual,
    #[token(">=")]
    GreaterThanOrEqual,
    #[token("==")]
    BoolEquals,
    #[token("!=")]
    NotEquals,

    #[token("if")]
    If,
    #[token("else")]
    Else,

    #[token("...")]
    ClosedRange,
    #[token("..<")]
    HalfOpenRange,
    #[token("let")]
    Let,
    #[token("for")]
    For,
    #[token("in")]
    In,
    #[token("break")]
    Break,
    #[token("while")]
    While,
    #[token("loop")]
    Loop,
    #[token("fn")]
    Fn,
    #[token("return")]
    Return,
    #[token(";")]
    Semicolon,

    #[token("|")]
    Pipe,

    #[token("{")]
    LCurly,

    #[token("}")]
    RCurly,

    #[token("(")]
    LParen,

    #[token(")")]
    RParen,

    #[token("[")]
    LSquare,

    #[token("]")]
    RSquare,

    #[token("struct")]
    Struct,

    #[token(":")]
    Colon,

    #[regex("0|([1-9][0-9]*)", priority = 3, callback = |lex| lex.slice().parse::<isize>().ok())]
    Integer(isize),

    #[regex(r"0|([1-9][0-9]*(.[0-9]+)?)", priority = 1, callback = |lex| lex.slice().parse::<f64>().ok())]
    Float(f64),

    #[regex("[a-zA-Z_][a-zA-Z_0-9]*")]
    Ident(&'a str),

    /// Sentinel emitted by the streaming lexer when input cannot be tokenised.
    /// The parser treats this as an unexpected token and reports it through
    /// chumsky's normal error machinery; the offending text can be recovered
    /// from the span.
    Error,
}

impl Display for Token<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Token::Arrow => write!(f, "->"),
            Token::Colon => write!(f, ":"),
            Token::Dot => write!(f, "."),
            Token::Fn => write!(f, "fn"),
            Token::Struct => write!(f, "struct"),
            Token::Return => write!(f, "return"),
            Token::Bang => write!(f, "!"),
            Token::RCurly => write!(f, "}}"),
            Token::LCurly => write!(f, "{{"),
            Token::AddEquals => write!(f, "+="),
            Token::MinusEquals => write!(f, "-="),
            Token::MultiplyEquals => write!(f, "*="),
            Token::DivideEquals => write!(f, "/="),
            Token::Equals => write!(f, "="),
            Token::Plus => write!(f, "+"),
            Token::Minus => write!(f, "-"),
            Token::Divide => write!(f, "/"),
            Token::Multiply => write!(f, "*"),
            Token::Let => write!(f, "let"),
            Token::For => write!(f, "for"),
            Token::Break => write!(f, "break"),
            Token::HalfOpenRange => write!(f, "..<"),
            Token::ClosedRange => write!(f, "..."),
            Token::In => write!(f, "in"),
            Token::While => write!(f, "while"),
            Token::Loop => write!(f, "loop"),
            Token::Semicolon => write!(f, ";"),
            Token::LParen => write!(f, "("),
            Token::RParen => write!(f, ")"),
            Token::Integer(n) => write!(f, "{}", n),
            Token::Ident(s) => write!(f, "{}", s),
            Token::LessThan => write!(f, "<"),
            Token::GreaterThan => write!(f, ">"),
            Token::LessThanOrEqual => write!(f, "<="),
            Token::GreaterThanOrEqual => write!(f, ">="),
            Token::Comma => write!(f, ","),
            Token::True => write!(f, "true"),
            Token::False => write!(f, "false"),
            Token::BoolEquals => write!(f, "=="),
            Token::NotEquals => write!(f, "!="),
            Token::If => write!(f, "if"),
            Token::Else => write!(f, "else"),
            Token::Float(float) => write!(f, "{float}"),
            Token::LSquare => write!(f, "["),
            Token::RSquare => write!(f, "]"),
            Token::Pipe => write!(f, "|"),
            Token::Enum => write!(f, "enum"),
            Token::Match => write!(f, "match"),
            Token::FatArrow => write!(f, "=>"),
            Token::Error => write!(f, "<error>"),
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("Invalid token '{raw}' found at {span:?}")]
pub struct TokenisationError<'a> {
    pub span: std::ops::Range<usize>,
    pub raw: &'a str,
}

pub type SpannedToken<'a> = (Span, Token<'a>);

pub fn tokenise(input: &str) -> impl Iterator<Item = SpannedToken<'_>> {
    Token::lexer(input)
        .spanned()
        .map(|(result, span)| (span, result.unwrap_or(Token::Error)))
}

// pub fn untokenise<'a>(input: impl Iterator<Item = Token<'a>>) -> String {
//     let mut buffer = String::new();

//     for token in input {
//         match token {
//             Token::Equals => todo!(),
//             Token::Plus => todo!(),
//             Token::Minus => todo!(),
//             Token::Divide => todo!(),
//             Token::Multiply => todo!(),
//             Token::Let => todo!(),
//             Token::Semicolon => todo!(),
//             Token::LParen => todo!(),
//             Token::RParen => todo!(),
//             Token::Integer(_) => todo!(),
//             Token::Ident(_) => todo!(),
//         }
//     }
// }

#[cfg(test)]
mod tests {
    use proptest::{prop_assert, proptest};

    proptest! {
        #[test]
        fn test_addition(a in 0..10, b in 0..10) {
            prop_assert!(a + b <= 18);
        }
        // #[test]
        // fn test_lexing_v2() {
        //     // let mut reader = Cursor::new("1 +   101  ");

        //     let lexer = Token::lexer("1 +   101  ");

        //     assert_eq!(
        //         lexer.collect::<Result<Vec<_>, _>>().unwrap(),
        //         &[Token::Integer(1), Token::Plus, Token::Integer(101)]
        //     );
        // }
    }
}
