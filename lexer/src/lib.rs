#![feature(iter_collect_into)]

pub use logos::Logos;

// pub trait LexerExt: BufReadCharsExt {
//     fn lexer(&mut self) -> Lexer<'_, Self>;
// }

// pub struct Lexer<'a, Reader: BufRead + ?Sized> {
//     source: Peekable<Chars<'a, Reader>>,
// }

// impl<T: BufReadCharsExt + ?Sized> LexerExt for T {
//     fn lexer(&mut self) -> Lexer<'_, T> {
//         Lexer {
//             source: self.chars().peekable(),
//         }
//     }
// }

// impl<Reader: BufRead + ?Sized> Lexer<'_, Reader> {
//     fn inner_lex(&mut self) -> Result<Option<Token>, LexingError> {
//         while let Some(char) = self.source.next().transpose()? {
//             match char {
//                 digit if char.is_ascii_digit() => {
//                     let mut literal = String::from(digit);

//                     self.source
//                         .peeking_take_while(|token| {
//                             token.as_ref().is_ok_and(|e| e.is_ascii_digit())
//                         })
//                         .flatten()
//                         .collect_into(&mut literal);

//                     return Ok(Some(Token::IntegerLiteral(literal.parse()?)));
//                 }

//                 '+' => return Ok(Some(Token::Plus)),
//                 '-' => return Ok(Some(Token::Minus)),
//                 '*' => return Ok(Some(Token::Minus)),
//                 '/' => return Ok(Some(Token::Minus)),

//                 x if x.is_whitespace() => {}
//                 x => return Err(LexingError::UnexpectedCharacter(x)),
//             };
//         }

//         Ok(None)
//     }
// }

// impl<Reader: BufRead + ?Sized> Iterator for Lexer<'_, Reader> {
//     type Item = Result<Token, LexingError>;

//     fn next(&mut self) -> Option<Self::Item> {
//         self.inner_lex().transpose()
//     }
// }

// #[derive(Debug, PartialEq, Clone, Copy)]
// pub enum Token {
//     Plus,
//     Minus,
//     Slash,
//     Astrisk,
//     IntegerLiteral(isize),
// }

// #[derive(Debug, thiserror::Error)]
// pub enum LexingError {
//     #[error("Io Error: {0}")]
//     Io(#[from] std::io::Error),

//     #[error("Failed to parse lexed integer: {0}")]
//     ParseInt(#[from] ParseIntError),

//     #[error("Unexpected character {0}")]
//     UnexpectedCharacter(char),

//     #[error("Unexpected character {0}, expected {1}")]
//     UnexpectedCharacterExpected(char, char),
// }

// pub fn consume_integer_literal(
//     first: char,
//     iter: &mut Peekable<impl Iterator<Item = char>>,
// ) -> Result<Token, LexingError> {
//     let mut literal = String::new();

//     literal.push(first);

//     while let Some(char) = iter.peek() {
//         if char.is_ascii_digit() {
//             if let Some(char) = iter.next() {
//                 literal.push(char);
//                 continue;
//             }
//         }

//         break;
//     }

//     Ok(Token::IntegerLiteral(literal.parse()?))
// }

// pub fn lex(string: &str) -> Result<Vec<Token>, LexingError> {
//     let mut tokens = Vec::new();

//     // let cursor = Cursor::new(string.as_bytes());

//     // cursor.fil
//     let mut chars = string.chars().peekable();

//     while let Some(char) = chars.next() {
//         println!("Char: {char}");
//         match char {
//             _digit if char.is_ascii_digit() => {
//                 tokens.push(consume_integer_literal(_digit, &mut chars)?);
//             }

//             '+' => {
//                 tokens.push(Token::Plus);
//             }

//             _x if _x.is_whitespace() => {}
//             x => return Err(LexingError::UnexpectedCharacter(x)),
//         };
//     }

//     // chars.nex
//     // chars.pee

//     Ok(tokens)
// }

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
