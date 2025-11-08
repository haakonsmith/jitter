use chumsky::prelude::*;
pub use lexer;
use lexer::Token;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum BinaryOperator {
    Subtract,
    Add,
    Multiply,
    Divide,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum UnaryOperator {
    Negate,
}

#[derive(Debug, PartialEq, Clone)]
pub enum Expr {
    Integer(isize),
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

// pub enum Node {
//     // Integer literal.
//     Int(isize),

//     // Unary minus.
//     Neg(Box<Node>),

//     // Binary operators.
//     Add(Box<Node>, Box<Node>),
//     Sub(Box<Node>, Box<Node>),
//     Mul(Box<Node>, Box<Node>),
//     Div(Box<Node>, Box<Node>),
// }

fn parser<'src>()
-> impl Parser<'src, &'src [Token], Expr, chumsky::extra::Err<chumsky::error::Simple<'src, Token>>>
{
    recursive(|p| {
        let atom = {
            let parenthesized = p
                .clone()
                .delimited_by(just(Token::LParen), just(Token::RParen));

            let integer = select! {
                Token::Integer(n) => Expr::Integer(n),
            };

            parenthesized.or(integer)
        };

        let unary = just(Token::Minus)
            .repeated()
            .foldr(atom, |_op, rhs| Expr::unary(rhs, UnaryOperator::Negate));

        let binary_1 = unary.clone().foldl(
            just(Token::Multiply)
                .or(just(Token::Divide))
                .then(unary)
                .repeated(),
            |lhs, (op, rhs)| match op {
                Token::Multiply => Expr::binary(lhs, rhs, BinaryOperator::Multiply),
                Token::Divide => Expr::binary(lhs, rhs, BinaryOperator::Divide),
                _ => unreachable!(),
            },
        );

        let binary_2 = binary_1.clone().foldl(
            just(Token::Plus)
                .or(just(Token::Minus))
                .then(binary_1)
                .repeated(),
            |lhs, (op, rhs)| match op {
                Token::Plus => Expr::binary(lhs, rhs, BinaryOperator::Add),
                Token::Minus => Expr::binary(lhs, rhs, BinaryOperator::Subtract),
                _ => unreachable!(),
            },
        );

        binary_2
    })
}

// #[derive(Debug, PartialEq, Clone, Copy)]
// pub enum BinaryOperator {
//     Subtract,
//     Add,
//     Multiply,
//     Divide,
// }

// impl<'a> TryFrom<Token<'a>> for BinaryOperator {
//     type Error = ParsingError;

//     fn try_from(value: Token) -> Result<Self, Self::Error> {
//         match value {
//             Token::Plus => Ok(BinaryOperator::Add),
//             Token::Minus => Ok(BinaryOperator::Subtract),
//             Token::Slash => Ok(BinaryOperator::Divide),
//             Token::Astrisk => Ok(BinaryOperator::Multiply),
//             x => Err(ParsingError::UnexpectedToken(x)),
//         }
//     }
// }

// #[derive(Debug, PartialEq, Clone)]
// pub enum Node {
//     IntegerLiteral(isize),
//     Binary {
//         a: Box<Node>,
//         b: Box<Node>,
//         operator: BinaryOperator,
//     },
// }

// impl TryFrom<Token<'_>> for Node {
//     type Error = ParsingError;

//     fn try_from(value: Token) -> Result<Self, Self::Error> {
//         match value {
//             Token::IntegerLiteral(x) => Ok(Node::IntegerLiteral(x)),
//             x => Err(ParsingError::UnexpectedToken(x)),
//         }
//     }
// }

// impl Node {
//     pub fn integer(a: isize) -> Self {
//         Self::IntegerLiteral(a)
//     }

//     pub fn binary(a: Node, b: Node, operator: BinaryOperator) -> Self {
//         Self::Binary {
//             a: Box::new(a),
//             b: Box::new(b),
//             operator,
//         }
//     }
// }

// #[derive(Debug, thiserror::Error)]
// pub enum ParsingError<'a> {
//     #[error("Unexpected token {0:?}")]
//     UnexpectedToken(Token<'a>),

//     #[error("Lexing error {0}")]
//     Lexing(#[from] LexingError),
// }

// pub trait ParserExt: LexerExt {
//     fn parser(&mut self) -> Parser<'_, Self>;
// }

// impl<T: LexerExt + ?Sized> ParserExt for T {
//     fn parser(&mut self) -> Parser<'_, T> {
//         Parser {
//             lexer: self.lexer().peekable(),
//         }
//     }
// }

// pub struct Parser<'a, Reader: BufRead + ?Sized> {
//     lexer: Peekable<Lexer<'a, Reader>>,
// }

// macro_rules! next {
//     ($expr:expr) => {{
//         let Some(token) = $expr.next().transpose()? else {
//             return Ok(None);
//         };

//         println!("Token: {token:?}");
//         token
//     }};
// }

// macro_rules! take {
//     ($expr:expr) => {{
//         let Some(token) = $expr.next().transpose()? else {
//             break;
//         };

//         println!("Token: {token:?}");
//         token
//     }};
// }

// macro_rules! num {
//     ($expr:expr) => {{
//         match $expr {
//             Token::IntegerLiteral(x) => x,
//             token => return Err(ParsingError::UnexpectedToken(token)),
//         }
//     }};
// }

// impl<Reader: BufRead + ?Sized> Parser<'_, Reader> {
//     fn parse_ast(&mut self) -> Result<Vec<Node>, ParsingError> {
//         use Node as N;

//         let mut nodes: Vec<Node> = vec![];

//         // while let Some(node) = self.next().transpose()? {}
//         // while let Some(token) = self.lexer {

//         // }
//         // for token in self.lexer {

//         // }

//         loop {
//             let token = take!(self.lexer);

//             match token {
//                 e @ Token::Plus | e @ Token::Minus => {
//                     let Some(last) = nodes.last_mut() else {
//                         return Err(ParsingError::UnexpectedToken(token));
//                     };

//                     let operand = num!(take!(self.lexer));

//                     *last = N::Binary {
//                         a: Box::new(last.clone()),
//                         b: Box::new(N::IntegerLiteral(operand)),
//                         operator: e.try_into()?,
//                     };
//                 }

//                 Token::IntegerLiteral(a) => {
//                     let operator = take!(self.lexer).try_into()?;
//                     let b = num!(take!(self.lexer));

//                     nodes.push(N::Binary {
//                         a: Box::new(N::IntegerLiteral(a)),
//                         b: Box::new(N::IntegerLiteral(b)),
//                         operator,
//                     });
//                 }
//                 x => return Err(ParsingError::UnexpectedToken(x)),
//             }
//         }

//         Ok(nodes)
//     }

//     fn inner_parse(&mut self) -> Result<Option<Node>, ParsingError> {
//         use Node as N;

//         let token = next!(self.lexer);

//         match token {
//             Token::Plus => todo!(),
//             Token::Minus => todo!(),
//             Token::IntegerLiteral(a) => {
//                 let operator = next!(self.lexer).try_into()?;
//                 let b = match next!(self.lexer) {
//                     Token::IntegerLiteral(x) => x,
//                     token => return Err(ParsingError::UnexpectedToken(token)),
//                 };

//                 Ok(Some(N::Binary {
//                     a: Box::new(N::IntegerLiteral(a)),
//                     b: Box::new(N::IntegerLiteral(b)),
//                     operator,
//                 }))
//             }
//             x => Err(ParsingError::UnexpectedToken(x)),
//         }
//     }
// }

// impl<Reader: BufRead + ?Sized> Iterator for Parser<'_, Reader> {
//     type Item = Result<Node, ParsingError>;

//     fn next(&mut self) -> Option<Self::Item> {
//         self.inner_parse().transpose()
//     }
// }

// pub fn start_integer_literal(
//     token: &Token,
//     tokens: Peekable<impl Iterator<Item = &Token>>,
// ) -> Result<Expression, ParsingError> {
// }

// pub fn parse(tokens: &[Token]) -> Result<Vec<Expression>, ParsingError> {
//     use Expression as E;

//     // let mut active_expression = None;
//     let mut expressions = Vec::new();

//     for token in tokens {
//         match token {
//             Token::IntegerLiteral(x) => {
//                 start_integer_literal
//                 // *active = Some(E::IntegerLiteral(*x));
//             }
//             // (
//             //     operand @ Token::Plus | operand @ Token::Minus,
//             //     active @ Some(E::IntegerLiteral(_)),
//             // ) => {
//             //     *active = Some(E::Unary(active));
//             // }
//             token => return Err(ParsingError::UnexpectedToken(token.clone())),
//         };
//     }

//     Ok(expressions)
// }
//

pub fn parse(input: &[Token]) -> ParseResult<Expr, Simple<'_, Token>> {
    let parser = parser();

    parser.parse(input)
}

#[cfg(test)]
mod tests {

    use lexer::tokenise;

    use super::*;

    #[test]
    fn test_parser_single_expr() {
        let tokens = tokenise("1 +   101  ").unwrap();

        assert_eq!(
            parse(&tokens).unwrap(),
            Expr::binary(Expr::Integer(1), Expr::Integer(101), BinaryOperator::Add)
        );
    }

    #[test]
    fn test_parser_nested_expr() {
        let tokens = tokenise("1 + 2 +   101  ").unwrap();

        assert_eq!(
            parse(&tokens).unwrap(),
            Expr::binary(
                Expr::binary(Expr::Integer(1), Expr::Integer(2), BinaryOperator::Add),
                Expr::Integer(101),
                BinaryOperator::Add
            )
        );
    }

    #[test]
    fn test_parser_nested_expr_subtract() {
        let tokens = tokenise("1 + 2 -   101  ").unwrap();

        assert_eq!(
            parse(&tokens).unwrap(),
            Expr::binary(
                Expr::binary(Expr::Integer(1), Expr::Integer(2), BinaryOperator::Add),
                Expr::Integer(101),
                BinaryOperator::Subtract
            )
        );
    }
}
