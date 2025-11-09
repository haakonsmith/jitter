use std::vec::IntoIter;

use chumsky::{
    input::{MappedInput, Stream, ValueInput},
    prelude::*,
};
pub use lexer;
use lexer::{Token, TokenisationError};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum BinaryOperator {
    Subtract,
    Add,
    Multiply,
    Divide,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum UnaryOperator {
    Negate,
}

#[derive(Debug, PartialEq, Clone, Eq)]
pub enum Expr<'a> {
    While {
        condition: Box<Expr<'a>>,
        body: Box<Expr<'a>>,
    },
    Loop(Box<Expr<'a>>),
    Block(Vec<Stmt<'a>>),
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

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Stmt<'a> {
    Expr(Expr<'a>),
    Assignment {
        lhs: &'a str,
        rhs: Expr<'a>,
        declaration: bool,
    },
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

/// Builds an expression parser that can reference a statement parser for while loop bodies
fn expr_parser<'tokens, 'src: 'tokens, I, S>(
    stmt: S,
) -> impl Parser<'tokens, I, Expr<'src>, extra::Err<Rich<'tokens, Token<'src>>>> + Clone
where
    I: ValueInput<'tokens, Token = Token<'src>, Span = SimpleSpan> + 'tokens,
    S: Parser<'tokens, I, Stmt<'src>, extra::Err<Rich<'tokens, Token<'src>>>> + Clone + 'tokens,
{
    recursive(|expr| {
        // Atoms: integers, identifiers, and parenthesized expressions
        let atom = choice((
            expr.clone()
                .delimited_by(just(Token::LParen), just(Token::RParen)),
            select! {
                Token::Integer(n) => Expr::Integer(n),
                Token::Ident(n) => Expr::Ident(n),
            },
        ));

        // Unary negation
        let unary = just(Token::Minus)
            .repeated()
            .foldr(atom, |_op, rhs| Expr::unary(rhs, UnaryOperator::Negate));

        // Binary operators with precedence
        let multiply_divide = unary.clone().foldl(
            choice((
                just(Token::Multiply).to(BinaryOperator::Multiply),
                just(Token::Divide).to(BinaryOperator::Divide),
            ))
            .then(unary)
            .repeated(),
            |lhs, (op, rhs)| Expr::binary(lhs, rhs, op),
        );

        let add_subtract = multiply_divide.clone().foldl(
            choice((
                just(Token::Plus).to(BinaryOperator::Add),
                just(Token::Minus).to(BinaryOperator::Subtract),
            ))
            .then(multiply_divide)
            .repeated(),
            |lhs, (op, rhs)| Expr::binary(lhs, rhs, op),
        );

        let block = stmt
            .clone()
            .separated_by(just(Token::Semicolon))
            .allow_trailing()
            .collect::<Vec<Stmt<'src>>>()
            .delimited_by(just(Token::LCurly), just(Token::RCurly))
            .map(Expr::Block);

        // While loops
        let while_loop = select! { Token::While }
            .ignore_then(add_subtract.clone())
            .then(block.clone())
            .map(|(condition, body)| Expr::While {
                condition: Box::new(condition),
                body: Box::new(body),
            });

        choice((while_loop, block, add_subtract))
    })
}

/// Builds a statement parser from an expression parser
fn stmt_parser<'tokens, 'src: 'tokens, I, E>(
    expr: E,
) -> impl Parser<'tokens, I, Stmt<'src>, extra::Err<Rich<'tokens, Token<'src>>>> + Clone
where
    I: ValueInput<'tokens, Token = Token<'src>, Span = SimpleSpan> + 'tokens,
    E: Parser<'tokens, I, Expr<'src>, extra::Err<Rich<'tokens, Token<'src>>>> + Clone + 'tokens,
{
    // Compound assignment: x += 1, x *= 2, etc.
    let compound_assignment = select! { Token::Ident(name) => name }
        .then(choice((
            just(Token::DivideEquals).to(BinaryOperator::Divide),
            just(Token::MultiplyEquals).to(BinaryOperator::Multiply),
            just(Token::AddEquals).to(BinaryOperator::Add),
            just(Token::MinusEquals).to(BinaryOperator::Subtract),
        )))
        .then(expr.clone())
        .map(|((lhs, op), rhs)| Stmt::Assignment {
            declaration: false,
            lhs,
            rhs: Expr::binary(Expr::Ident(lhs), rhs, op),
        });

    // Let binding: let x = 1
    let binding = just(Token::Let)
        .or_not()
        .map(|e| e.is_some())
        .then(select! { Token::Ident(name) => name })
        .then_ignore(just(Token::Equals))
        .then(expr.clone())
        .map(|((declaration, lhs), rhs)| Stmt::Assignment {
            lhs,
            rhs,
            declaration,
        });

    // Expression as statement
    let expr_stmt = expr.map(Stmt::Expr);

    choice((binding, compound_assignment, expr_stmt))
}

/// Parses a block of semicolon-separated statements
fn block_parser<'tokens, 'src: 'tokens, I>()
-> impl Parser<'tokens, I, Vec<Stmt<'src>>, extra::Err<Rich<'tokens, Token<'src>>>> + Clone
where
    I: ValueInput<'tokens, Token = Token<'src>, Span = SimpleSpan>,
{
    recursive(|stmt| {
        let expr = expr_parser(stmt.clone());
        stmt_parser(expr)
    })
    .separated_by(just(Token::Semicolon))
    .allow_trailing()
    .collect()
}

pub fn parse<'src>(
    input: impl ValueInput<'src, Token = Token<'src>, Span = SimpleSpan>,
) -> ParseResult<Vec<Stmt<'src>>, Rich<'src, Token<'src>>> {
    let parser = block_parser();

    parser.parse(input)
}

#[cfg(feature = "rich-errors")]
pub fn parse_rich<'src>(
    input: impl ValueInput<'src, Token = Token<'src>, Span = SimpleSpan>,
    value: &'src str,
) -> Result<Vec<Stmt<'src>>, Vec<ariadne::Report<'src, (&'src str, std::ops::Range<usize>)>>> {
    let (stmts, errors) = parse(input).into_output_errors();

    match (stmts, &errors[..]) {
        (Some(stmts), []) => Ok(stmts),
        (_, errs) => {
            let mut reports = vec![];
            for e in errs {
                use ariadne::*;

                let report = Report::build(ReportKind::Error, (value, e.span().into_range()))
                    .with_label(
                        Label::new((value, e.span().into_range()))
                            .with_message(e.reason().to_string())
                            .with_color(Color::Red),
                    )
                    .with_labels(e.contexts().map(|(label, span)| {
                        Label::new((value, span.into_range()))
                            .with_message(format!("while parsing this {label}"))
                            .with_color(Color::Yellow)
                    }))
                    .with_message(format!("Failed to parse"))
                    .finish();

                reports.push(report);
            }

            Err(reports)
        }
    }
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
    use Expr as E;
    use Stmt as S;

    // Source - https://stackoverflow.com/a
    // Posted by Veedrac, modified by community. See post 'Timeline' for change history
    // Retrieved 2025-11-08, License - CC BY-SA 4.0

    macro_rules! function {
        () => {{
            fn f() {}
            fn type_name_of<T>(_: T) -> &'static str {
                std::any::type_name::<T>()
            }
            let name = type_name_of(f);
            name.strip_suffix("::f").unwrap()
        }};
    }

    /// Macro to simplify parser tests
    /// Usage: test_parse!("input code" => expected_ast);
    macro_rules! test_parse {
        ($input:expr => $expected:expr) => {{
            let tokens = tokenise($input).unwrap();

            #[cfg(feature = "rich-errors")]
            {
                match parse_rich(tokens, function!()) {
                    Ok(x) => assert_eq!(x, ($expected)),
                    Err(x) => {
                        for rep in x {
                            use ariadne::Source;

                            rep.eprint((function!(), Source::from($input))).unwrap();
                        }
                    }
                }
            }
            #[cfg(not(feature = "rich-errors"))]
            assert_eq!(parse(tokens).unwrap(), $expected);
        }};
    }

    #[test]
    fn test_parser_single_expr() {
        test_parse!("1 +   101  " => [S::Expr(E::binary(
                E::Integer(1),
                E::Integer(101),
                BinaryOperator::Add
            ))]
        );
    }

    #[test]
    fn test_parser_assignment() {
        test_parse!("let x = 1;" => [
            S::Assignment {
                declaration: true,
                lhs: "x",
                rhs: E::Integer(1)
            }
        ]);
    }

    #[test]
    fn test_block_assignment() {
        test_parse!("let x = {let x = 1; x+=1; x }" => [
            S::Assignment {
                declaration: true,
                lhs: "x",
                rhs: E::Block(vec![
                    S::Assignment {
                        declaration: true,
                        lhs: "x",
                        rhs: E::Integer(1)
                    },
                    S::Assignment {
                        declaration: true,
                        lhs: "x",
                        rhs: E::binary(E::Ident("x"), E::Integer(1), BinaryOperator::Add)
                    },
                    S::Expr(E::Ident("x"))
                ])
            }
        ]);
    }

    #[test]
    fn test_loop_expr() {
        test_parse!("while 1 { let x = 1 }" => [
            S::Expr(E::While {
                condition: Box::new(E::Integer(1)),
                body: Box::new(E::Block(vec![S::Assignment {
                    declaration: true,
                    lhs: "x",
                    rhs: E::Integer(1)
                }]))
            })
        ]);

        test_parse!("let x = while 1 {}; while 1 {}" => [
                S::Assignment {
                    declaration: true,
                    lhs: "x",
                    rhs: E::While {
                        condition: Box::new(E::Integer(1)),
                        body: Box::new(E::Block(vec![]))
                    }
                },
                S::Expr(E::While {
                    condition: Box::new(E::Integer(1)),
                    body: Box::new(E::Block(vec![]))
                })
            ]
        );
    }

    #[test]
    fn test_parser_multi_while() {
        test_parse!("while 1 {}; while 1 {}" => [
            S::Expr(E::While {
                condition: Box::new(E::Integer(1)),
                body: Box::new(E::Block(vec![]))
            }),
            S::Expr(E::While {
                condition: Box::new(E::Integer(1)),
                body: Box::new(E::Block(vec![]))
            }),
        ]);
    }

    #[test]
    fn test_parser_multi_assignment() {
        test_parse!(
            "let x = 1;
            let y = 1;
            x + y;
            x += y;
            x += 1" => vec![
                S::Assignment {
                    declaration: true,
                    lhs: "x",
                    rhs: E::Integer(1)
                },
                S::Assignment {
                    declaration: true,
                    lhs: "y",
                    rhs: E::Integer(1)
                },
                S::Expr(E::binary(
                    E::Ident("x"),
                    E::Ident("y"),
                    BinaryOperator::Add
                )),
                S::Assignment {
                    declaration: true,
                    lhs: "x",
                    rhs: E::binary(E::Ident("x"), E::Ident("y"), BinaryOperator::Add)
                },
                S::Assignment {
                    declaration: true,
                    lhs: "x",
                    rhs: E::binary(E::Ident("x"), E::Integer(1), BinaryOperator::Add)
                },
            ]
        );
    }

    #[test]
    fn test_parser_nested_expr() {
        test_parse!("1 + 2 +   101  " => vec![
            Stmt::Expr(Expr::binary(
                Expr::binary(Expr::Integer(1), Expr::Integer(2), BinaryOperator::Add),
                Expr::Integer(101),
                BinaryOperator::Add
            ))
        ]);
    }

    #[test]
    fn test_parser_error() {
        let _tokens = tokenise("1 + ++2 +   101  ").unwrap();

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
        test_parse!("1 + 2 -   101  " => [
            S::Expr(E::binary(
                E::binary(E::Integer(1), E::Integer(2), BinaryOperator::Add),
                E::Integer(101),
                BinaryOperator::Subtract
            ))
        ]);
    }

    #[test]
    fn test_parenthesized_expr() {
        test_parse!("(1 + 2) * 3" => [
            S::Expr(E::binary(
                E::binary(E::Integer(1), E::Integer(2), BinaryOperator::Add),
                E::Integer(3),
                BinaryOperator::Multiply
            ))
        ]);
    }

    #[test]
    fn test_unary_negation() {
        test_parse!("--5" => [
            S::Expr(E::unary(
                E::unary(E::Integer(5), UnaryOperator::Negate),
                UnaryOperator::Negate
            ))
        ]);
    }

    #[test]
    fn test_complex_arithmetic() {
        test_parse!("1 + 2 * 3 - 4 / 2" => [
            S::Expr(E::binary(
                E::binary(
                    E::Integer(1),
                    E::binary(E::Integer(2), E::Integer(3), BinaryOperator::Multiply),
                    BinaryOperator::Add
                ),
                E::binary(E::Integer(4), E::Integer(2), BinaryOperator::Divide),
                BinaryOperator::Subtract
            ))
        ]);
    }

    #[test]
    fn test_nested_while_loops() {
        test_parse!("while 1 { while 2 { let x = 3 } }" => [
            S::Expr(E::While {
                condition: Box::new(E::Integer(1)),
                body: Box::new(E::Block(vec![
                    S::Expr(E::While {
                        condition: Box::new(E::Integer(2)),
                        body: Box::new(E::Block(vec![
                            S::Assignment {
                                declaration: true,
                                lhs: "x",
                                rhs: E::Integer(3)
                            }
                        ]))
                    })
                ]))
            })
        ]);
    }

    #[test]
    fn test_while_with_complex_condition() {
        test_parse!("while x + 1 { y *= 2 }" => [
            S::Expr(E::While {
                condition: Box::new(E::binary(E::Ident("x"), E::Integer(1), BinaryOperator::Add)),
                body: Box::new(E::Block(vec![
                    S::Assignment {
                        declaration: true,
                        lhs: "y",
                        rhs: E::binary(E::Ident("y"), E::Integer(2), BinaryOperator::Multiply)
                    }
                ]))
            })
        ]);
    }

    #[test]
    fn test_mixed_statements() {
        test_parse!("let a = 5; a; a += 10; while a { a -= 1 }" => [
            S::Assignment {
                declaration: true,
                lhs: "a",
                rhs: E::Integer(5)
            },
            S::Expr(E::Ident("a")),
            S::Assignment {
                declaration: true,
                lhs: "a",
                rhs: E::binary(E::Ident("a"), E::Integer(10), BinaryOperator::Add)
            },
            S::Expr(E::While {
                condition: Box::new(E::Ident("a")),
                body: Box::new(E::Block(vec![
                    S::Assignment {
                        declaration: true,
                        lhs: "a",
                        rhs: E::binary(E::Ident("a"), E::Integer(1), BinaryOperator::Subtract)
                    }
                ]))
            })
        ]);
    }

    #[test]
    fn test_identifiers() {
        test_parse!("foo + bar * baz" => [
            S::Expr(E::binary(
                E::Ident("foo"),
                E::binary(E::Ident("bar"), E::Ident("baz"), BinaryOperator::Multiply),
                BinaryOperator::Add
            ))
        ]);
    }

    #[test]
    fn test_all_compound_assignments() {
        test_parse!("x += 1; y -= 2; z *= 3; w /= 4" => [
            S::Assignment {
                declaration: true,
                lhs: "x",
                rhs: E::binary(E::Ident("x"), E::Integer(1), BinaryOperator::Add)
            },
            S::Assignment {
                declaration: true,
                lhs: "y",
                rhs: E::binary(E::Ident("y"), E::Integer(2), BinaryOperator::Subtract)
            },
            S::Assignment {
                declaration: true,
                lhs: "z",
                rhs: E::binary(E::Ident("z"), E::Integer(3), BinaryOperator::Multiply)
            },
            S::Assignment {
                declaration: true,
                lhs: "w",
                rhs: E::binary(E::Ident("w"), E::Integer(4), BinaryOperator::Divide)
            }
        ]);
    }

    #[test]
    fn test_deeply_nested_parens() {
        test_parse!("((1 + 2) * (3 + 4))" => [
            S::Expr(E::binary(
                E::binary(E::Integer(1), E::Integer(2), BinaryOperator::Add),
                E::binary(E::Integer(3), E::Integer(4), BinaryOperator::Add),
                BinaryOperator::Multiply
            ))
        ]);
    }

    #[test]
    fn test_trailing_semicolons() {
        test_parse!("1; 2; 3;" => [
            S::Expr(E::Integer(1)),
            S::Expr(E::Integer(2)),
            S::Expr(E::Integer(3))
        ]);
    }
}
