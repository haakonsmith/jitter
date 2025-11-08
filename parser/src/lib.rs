use std::vec::IntoIter;

use chumsky::{
    input::{MappedInput, Stream, ValueInput},
    prelude::*,
};
pub use lexer;
use lexer::{Token, TokenisationError};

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
pub enum Expr<'a> {
    Ident(&'a str),
    Integer(isize),
    Unary {
        a: Box<Expr<'a>>,
        operator: UnaryOperator,
    },
    Binary {
        a: Box<Expr<'a>>,
        b: Box<Expr<'a>>,
        operator: BinaryOperator,
    },
}

#[derive(Debug, PartialEq, Clone)]
pub enum Stmt<'a> {
    Expr(Expr<'a>),
    Assignment { lhs: &'a str, rhs: Expr<'a> },
}

impl<'a> Expr<'a> {
    pub fn binary(a: Expr<'a>, b: Expr<'a>, operator: BinaryOperator) -> Self {
        Self::Binary {
            a: Box::new(a),
            b: Box::new(b),
            operator,
        }
    }

    pub fn unary(a: Expr<'a>, operator: UnaryOperator) -> Self {
        Self::Unary {
            a: Box::new(a),
            operator,
        }
    }
}

fn expr_parser<'tokens, 'src: 'tokens, I>()
-> impl Parser<'tokens, I, Expr<'src>, extra::Err<Rich<'tokens, Token<'src>>>>
where
    I: ValueInput<'tokens, Token = Token<'src>, Span = SimpleSpan>,
{
    // fn expr_parser<'src>() -> impl Parser<
    //     'src,
    //     &'src [SpannedToken<'src>],
    //     Expr<'src>,
    //     chumsky::extra::Err<chumsky::error::Rich<'src, Token<'src>, SimpleSpan>>,
    // > + Clone {
    recursive(|p| {
        let atom = {
            let parenthesized = p
                .clone()
                .delimited_by(just(Token::LParen), just(Token::RParen));

            let integer = select! {
                Token::Integer(n) => Expr::Integer(n),
                Token::Ident(n) => Expr::Ident(n),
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

fn stmt_parser<'tokens, 'src: 'tokens, I>()
-> impl Parser<'tokens, I, Stmt<'src>, extra::Err<Rich<'tokens, Token<'src>>>>
where
    I: ValueInput<'tokens, Token = Token<'src>, Span = SimpleSpan>,
{
    choice((
        expr_parser().map(Stmt::Expr),
        select! { Token::Let }
            .ignore_then(select! { Token::Ident(name) => name })
            .then_ignore(just(Token::Equals))
            .then(expr_parser())
            .map(|(lhs, rhs)| Stmt::Assignment { lhs, rhs }),
    ))
}

fn lang_parser<'tokens, 'src: 'tokens, I>()
-> impl Parser<'tokens, I, Vec<Stmt<'src>>, extra::Err<Rich<'tokens, Token<'src>>>>
where
    I: ValueInput<'tokens, Token = Token<'src>, Span = SimpleSpan>,
{
    stmt_parser()
        .separated_by(just(Token::Semicolon))
        .allow_trailing()
        .collect()
}

pub fn parse<'src>(
    input: impl ValueInput<'src, Token = Token<'src>, Span = SimpleSpan>,
) -> ParseResult<Vec<Stmt<'src>>, Rich<'src, Token<'src>>> {
    let parser = lang_parser();

    parser.parse(input)
}

pub fn tokenise<'a>(
    input: &'a str,
) -> Result<
    MappedInput<
        Token<'a>,
        SimpleSpan,
        Stream<
            std::iter::Map<
                IntoIter<(std::ops::Range<usize>, Token<'a>)>,
                impl FnMut((std::ops::Range<usize>, Token<'a>)) -> (Token<'a>, SimpleSpan) + 'a,
            >,
        >,
        impl Fn((Token<'a>, SimpleSpan)) -> (Token<'a>, SimpleSpan) + 'a,
    >,
    TokenisationError<'a>,
> {
    let toks = lexer::tokenise(input)?;

    // Ok(toks.into_iter().map(|e| (e.1, e.0.into())).collect())
    Ok(
        Stream::from_iter(toks.into_iter().map(|e| (e.1, SimpleSpan::from(e.0))))
            // Tell chumsky to split the (Token, SimpleSpan) stream into its parts so that it can handle the spans for us
            // This involves giving chumsky an 'end of input' span: we just use a zero-width span at the end of the string
            .map((0..input.len()).into(), |(t, s): (_, _)| (t, s)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parser_single_expr() {
        let tokens = tokenise("1 +   101  ").unwrap();

        let parser = lang_parser();

        assert_eq!(
            parser.parse(tokens).unwrap(),
            vec![Stmt::Expr(Expr::binary(
                Expr::Integer(1),
                Expr::Integer(101),
                BinaryOperator::Add
            ))]
        );
    }

    #[test]
    fn test_parser_assignment() {
        let tokens = tokenise("let x = 1;").unwrap();

        assert_eq!(
            parse(tokens).unwrap(),
            vec![Stmt::Assignment {
                lhs: "x",
                rhs: Expr::Integer(1)
            }]
        );
    }

    #[test]
    fn test_parser_multi_assignment() {
        let tokens = tokenise(
            "let x = 1;
            let y = 1;
            x + y;",
        )
        .unwrap();

        assert_eq!(
            parse(tokens).unwrap(),
            vec![
                Stmt::Assignment {
                    lhs: "x",
                    rhs: Expr::Integer(1)
                },
                Stmt::Assignment {
                    lhs: "y",
                    rhs: Expr::Integer(1)
                },
                Stmt::Expr(Expr::binary(
                    Expr::Ident("x"),
                    Expr::Ident("y"),
                    BinaryOperator::Add
                ))
            ]
        );
    }

    #[test]
    fn test_parser_nested_expr() {
        let tokens = tokenise("1 + 2 +   101  ").unwrap();

        assert_eq!(
            parse(tokens).unwrap(),
            vec![Stmt::Expr(Expr::binary(
                Expr::binary(Expr::Integer(1), Expr::Integer(2), BinaryOperator::Add),
                Expr::Integer(101),
                BinaryOperator::Add
            ))]
        );
    }

    #[test]
    fn test_parser_error() {
        let tokens = tokenise("1 + ++2 +   101  ").unwrap();

        // assert_eq!(
        //     parse(&tokens),
        //     vec![Expr::binary(
        //         Expr::binary(Expr::Integer(1), Expr::Integer(2), BinaryOperator::Add),
        //         Expr::Integer(101),
        //         BinaryOperator::Add
        //     )]
        // );
    }

    #[test]
    fn test_parser_nested_expr_subtract() {
        let tokens = tokenise("1 + 2 -   101  ").unwrap();

        assert_eq!(
            parse(tokens).unwrap(),
            vec![Stmt::Expr(Expr::binary(
                Expr::binary(Expr::Integer(1), Expr::Integer(2), BinaryOperator::Add),
                Expr::Integer(101),
                BinaryOperator::Subtract
            ))]
        );
    }
}
