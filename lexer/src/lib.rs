#![feature(iter_collect_into)]

pub use logos::Logos;

#[derive(Logos, Debug, PartialEq, Clone, Eq, Hash)]
#[logos(skip r"[ \t\n\f]+")] // Ignore this regex pattern between tokens
pub enum Token {
    // Tokens can be literal strings, of any length.
    #[token("+")]
    Plus,
    #[token("-")]
    Minus,
    #[token("/")]
    Divide,
    #[token("*")]
    Multiply,

    #[token("(")]
    LParen,

    #[token(")")]
    RParen,

    #[regex("[1-9][0-9]*", |lex| lex.slice().parse::<isize>().ok())]
    Integer(isize),
}

pub fn tokenise(input: &str) -> Result<Vec<Token>, ()> {
    let lexer = Token::lexer(input);

    let tokens = lexer.collect::<Result<Vec<_>, _>>();

    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lexing_v2() {
        // let mut reader = Cursor::new("1 +   101  ");

        let lexer = Token::lexer("1 +   101  ");

        assert_eq!(
            lexer.collect::<Result<Vec<_>, _>>().unwrap(),
            &[Token::Integer(1), Token::Plus, Token::Integer(101)]
        );
    }
}
