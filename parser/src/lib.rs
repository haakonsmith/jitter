pub use chumsky::error::*;
use chumsky::{input::Stream, prelude::*};
pub use lexer;

use lexer::Token;

use ast::*;
// Disambiguate from chumsky::prelude::Spanned, which collides with ast::Spanned via glob.
use ast::Spanned;

mod alias;
use alias::*;

/// Combine two spans into one covering both endpoints.
fn join_spans(a: &Span, b: &Span) -> Span {
    a.start.min(b.start)..a.end.max(b.end)
}

/// Wrap a parser so its output is annotated with the source span chumsky tracked for it.
fn spanned<'tokens, 'src: 'tokens, I, P, T>(p: P) -> impl TokenParser<'tokens, 'src, I, Spanned<T>>
where
    I: TokenInput<'tokens, 'src>,
    P: TokenParser<'tokens, 'src, I, T> + 'tokens,
    T: 'tokens,
{
    p.map_with(|node, e| {
        let span: SimpleSpan = e.span();
        Spanned::new(node, span.into_range())
    })
}

/// Builds a `stmt* expr?` block combinator from the given stmt and expr parsers
fn block_body<'tokens, 'src: 'tokens, I: TokenInput<'tokens, 'src>>(
    stmt: impl TokenParser<'tokens, 'src, I, Spanned<Stmt>> + 'tokens,
    expr: impl TokenParser<'tokens, 'src, I, Spanned<Expr>> + 'tokens,
) -> impl TokenParser<'tokens, 'src, I, Vec<Spanned<Stmt>>> {
    stmt.then_ignore(just(Token::Semicolon).or_not())
        .repeated()
        .collect::<Vec<Spanned<Stmt>>>()
        .then(expr.or_not())
        .map(|(mut stmts, return_expr)| {
            if let Some(return_expr) = return_expr {
                let span = return_expr.span.clone();
                stmts.push(Spanned::new(Stmt::Expr(return_expr), span));
            }
            stmts
        })
        .boxed()
}

/// Pattern parser. Self-contained — patterns don't reference expressions in v1
/// (no `n if n > 0` guards, no literal-expr patterns), so we don't need to thread `expr` through.
fn pattern_parser<'tokens, 'src: 'tokens, I: TokenInput<'tokens, 'src> + 'tokens>()
-> impl TokenParser<'tokens, 'src, I, Spanned<Pattern>> {
    recursive(|pattern: Recursive<dyn Parser<'_, I, Spanned<Pattern>, extra::Err<Rich<'_, Token<'_>>>>>| {
        // Literal patterns: `1`, `1.5`, `true`, `false`.
        let lit = spanned(select! {
            Token::Integer(n) => Pattern::Literal(Lit::Integer(n)),
            Token::Float(f)   => Pattern::Literal(Lit::Float(OrderedFloat(f))),
            Token::True       => Pattern::Literal(Lit::Bool(true)),
            Token::False      => Pattern::Literal(Lit::Bool(false)),
        });

        // `Name { field: pat, field, ... }` — variant pattern. The shorthand `{ x }` desugars
        // to `{ x: <bind x> }`, matching the analogous `Foo { x }` shorthand in struct init
        // (if/when we add it; for now this just parses the explicit form too).
        let field_pat = spanned(select! { Token::Ident(name) => name.to_owned() })
            .then(just(Token::Colon).ignore_then(pattern.clone()).or_not())
            .map(|(name, sub)| {
                let span = name.span.clone();
                let sub = sub.unwrap_or_else(|| {
                    Spanned::new(Pattern::Bind(name.node.clone()), span)
                });
                (name.node, sub)
            });

        let variant = spanned(
            select! { Token::Ident(name) => name.to_owned() }
                .then(
                    field_pat
                        .separated_by(just(Token::Comma))
                        .allow_trailing()
                        .collect::<Vec<(String, Spanned<Pattern>)>>()
                        .delimited_by(just(Token::LCurly), just(Token::RCurly)),
                )
                .map(|(name, fields)| Pattern::Variant { name, fields }),
        );

        // Bare ident — `_` is wildcard, anything else is a binding.
        let bind_or_wild = spanned(select! {
            Token::Ident(name) if name == "_" => Pattern::Wildcard,
            Token::Ident(name) => Pattern::Bind(name.to_owned()),
        });

        // Variant must come before bind_or_wild so `Foo {...}` doesn't get eaten as `Bind("Foo")`.
        choice((lit, variant, bind_or_wild)).boxed()
    })
}

/// Postfix operator applied to a receiver expression. Each variant becomes a different
/// `Expr` shape in the foldl below — keeping them in one enum lets `choice((..))` produce
/// a single uniform `Spanned<Suffix>` stream.
enum Suffix {
    /// `.method(args)`
    MethodCall {
        method: String,
        args: Vec<Spanned<Expr>>,
    },
    /// `[index_expr]`
    Index(Spanned<Expr>),
    /// `.field`
    Field(String),
    /// `(args)` — bare call (receiver is the function value).
    Call(Vec<Spanned<Expr>>),
    /// `.match { pat => body, ... }` — postfix match. The receiver becomes the scrutinee.
    Match(Vec<MatchArm>),
}

/// Builds precedence climbing from an atom parser: unary → postfix → mul/div → add/sub → comparison
fn prec_climb<'tokens, 'src: 'tokens, I: TokenInput<'tokens, 'src> + 'tokens>(
    atom: impl TokenParser<'tokens, 'src, I, Spanned<Expr>> + 'tokens,
    expr: impl TokenParser<'tokens, 'src, I, Spanned<Expr>> + 'tokens,
) -> impl TokenParser<'tokens, 'src, I, Spanned<Expr>> {
    let unary_op = spanned(choice((
        just(Token::Minus).to(UnaryOperator::Negate),
        just(Token::Bang).to(UnaryOperator::Invert),
    )));

    let unary = unary_op
        .repeated()
        .foldr(atom, |op, rhs| {
            let span = join_spans(&op.span, &rhs.span);
            Spanned::new(
                Expr::Unary {
                    a: Box::new(rhs),
                    operator: op.node,
                },
                span,
            )
        })
        .boxed();

    let pattern = pattern_parser();

    let match_arm = pattern
        .clone()
        .then_ignore(just(Token::FatArrow))
        .then(expr.clone())
        .map(|(pattern, body)| MatchArm { pattern, body });

    let match_arms = match_arm
        .separated_by(just(Token::Comma))
        .allow_trailing()
        .collect::<Vec<MatchArm>>()
        .delimited_by(just(Token::LCurly), just(Token::RCurly));

    let postfix = unary
        .clone()
        .foldl(
            choice((
                // Method call: .method(args)
                spanned(
                    just(Token::Dot)
                        .ignore_then(select! { Token::Ident(name) => name.to_owned() })
                        .then(
                            expr.clone()
                                .separated_by(just(Token::Comma))
                                .allow_trailing()
                                .collect::<Vec<Spanned<Expr>>>()
                                .delimited_by(just(Token::LParen), just(Token::RParen)),
                        )
                        .map(|(method, args)| Suffix::MethodCall { method, args }),
                ),
                // Postfix match: .match { arms }  (must come before .field so `match` keyword wins)
                spanned(
                    just(Token::Dot)
                        .ignore_then(just(Token::Match))
                        .ignore_then(match_arms.clone())
                        .map(Suffix::Match),
                ),
                // Index access: [expr]
                spanned(
                    expr.clone()
                        .delimited_by(just(Token::LSquare), just(Token::RSquare))
                        .map(Suffix::Index),
                ),
                // Field access: .field
                spanned(
                    just(Token::Dot)
                        .ignore_then(select! { Token::Ident(name) => name.to_owned() })
                        .map(Suffix::Field),
                ),
                // Function call: (args)
                spanned(
                    expr.clone()
                        .separated_by(just(Token::Comma))
                        .allow_trailing()
                        .collect::<Vec<Spanned<Expr>>>()
                        .delimited_by(just(Token::LParen), just(Token::RParen))
                        .map(Suffix::Call),
                ),
            ))
            .repeated(),
            |receiver, suffix| {
                let span = join_spans(&receiver.span, &suffix.span);
                let node = match suffix.node {
                    Suffix::MethodCall { method, args } => Expr::MethodCall {
                        reciever: Box::new(receiver),
                        method,
                        args,
                    },
                    Suffix::Index(idx) => Expr::IndexAccess {
                        reciever: Box::new(receiver),
                        expr: Box::new(idx),
                    },
                    Suffix::Field(name) => Expr::FieldAccess {
                        reciever: Box::new(receiver),
                        accessor: name,
                    },
                    Suffix::Call(args) => Expr::Call(Box::new(receiver), args),
                    Suffix::Match(arms) => Expr::Match {
                        scrutinee: Box::new(receiver),
                        arms,
                    },
                };
                Spanned::new(node, span)
            },
        )
        .boxed();

    let multiply_divide = postfix
        .clone()
        .foldl(
            choice((
                just(Token::Multiply).to(BinaryOperator::Multiply),
                just(Token::Divide).to(BinaryOperator::Divide),
            ))
            .then(postfix)
            .repeated(),
            |lhs, (op, rhs)| {
                let span = join_spans(&lhs.span, &rhs.span);
                Spanned::new(
                    Expr::Binary {
                        a: Box::new(lhs),
                        b: Box::new(rhs),
                        operator: op,
                    },
                    span,
                )
            },
        )
        .boxed();

    let add_subtract = multiply_divide
        .clone()
        .foldl(
            choice((
                just(Token::Plus).to(BinaryOperator::Add),
                just(Token::Minus).to(BinaryOperator::Subtract),
            ))
            .then(multiply_divide)
            .repeated(),
            |lhs, (op, rhs)| {
                let span = join_spans(&lhs.span, &rhs.span);
                Spanned::new(
                    Expr::Binary {
                        a: Box::new(lhs),
                        b: Box::new(rhs),
                        operator: op,
                    },
                    span,
                )
            },
        )
        .boxed();

    add_subtract
        .clone()
        .foldl(
            choice((
                just(Token::LessThan).to(BinaryOperator::LessThan),
                just(Token::GreaterThan).to(BinaryOperator::GreaterThan),
                just(Token::LessThanOrEqual).to(BinaryOperator::LessThanOrEqual),
                just(Token::GreaterThanOrEqual).to(BinaryOperator::GreaterThanOrEqual),
                just(Token::BoolEquals).to(BinaryOperator::Equals),
                just(Token::NotEquals).to(BinaryOperator::NotEquals),
            ))
            .then(add_subtract)
            .repeated(),
            |lhs, (op, rhs)| {
                let span = join_spans(&lhs.span, &rhs.span);
                Spanned::new(
                    Expr::Binary {
                        a: Box::new(lhs),
                        b: Box::new(rhs),
                        operator: op,
                    },
                    span,
                )
            },
        )
        .boxed()
}

/// Try to interpret an expression as a place (assignment target).
fn expr_to_place(e: Spanned<Expr>) -> Result<Spanned<Place>, Spanned<Expr>> {
    let span = e.span.clone();
    match e.node {
        Expr::Ident(name) => Ok(Spanned::new(Place::Ident(name), span)),
        Expr::IndexAccess { reciever, expr } => Ok(Spanned::new(
            Place::Index {
                receiver: reciever,
                index: expr,
            },
            span,
        )),
        Expr::FieldAccess { reciever, accessor } => Ok(Spanned::new(
            Place::Field {
                receiver: reciever,
                field: accessor,
            },
            span,
        )),
        node => Err(Spanned::new(node, span)),
    }
}

/// Builds an expression parser that can reference a statement parser for while loop bodies
fn expr_parser<'tokens, 'src: 'tokens, I: TokenInput<'tokens, 'src> + 'tokens>(
    stmt: impl TokenParser<'tokens, 'src, I, Spanned<Stmt>> + 'tokens,
) -> impl TokenParser<'tokens, 'src, I, Spanned<Expr>> {
    recursive(|expr| {
        let struct_init = spanned(
            select! { Token::Ident(name) => name.to_owned() }
                .then(
                    select! { Token::Ident(name) => name.to_owned() }
                        .then_ignore(just(Token::Colon))
                        .then(expr.clone())
                        .map(|(name, expr)| MemberInit { name, expr })
                        .separated_by(just(Token::Comma))
                        .allow_trailing()
                        .collect::<Vec<MemberInit>>()
                        .delimited_by(just(Token::LCurly), just(Token::RCurly)),
                )
                .map(|(name, members)| Expr::StructInit { name, members }),
        )
        .boxed();

        let literal = spanned(select! {
            Token::Float(n) => Expr::Float(ast::OrderedFloat(n)),
            Token::Integer(n) => Expr::Integer(n),
            Token::Ident(n) => Expr::Ident(n.to_owned()),
            Token::True => Expr::Bool(true),
            Token::False => Expr::Bool(false),
        });

        // Atoms: integers, identifiers, parenthesized expressions, etc
        let atom = choice((
            expr.clone()
                .delimited_by(just(Token::LParen), just(Token::RParen)),
            choice((struct_init, literal.clone())),
        ));

        // Atoms without struct init — used in positions where a block follows
        // (if/while/for conditions) to avoid ambiguity with `Ident { ... }`
        let atom_no_struct = choice((
            expr.clone()
                .delimited_by(just(Token::LParen), just(Token::RParen)),
            literal,
        ));

        let comparision = prec_climb(atom, expr.clone());

        // Without struct init — for if/while/for conditions to avoid `ident { }` ambiguity
        let no_struct_comparision = prec_climb(atom_no_struct, expr.clone());

        let block = block_body(stmt.clone(), expr.clone())
            .delimited_by(just(Token::LCurly), just(Token::RCurly));

        let place = expr
            .clone()
            .try_map(|e, span| {
                expr_to_place(e).map_err(|_| {
                    Rich::custom(
                        span,
                        "expected assignable place (identifier or field access)",
                    )
                })
            })
            .boxed();

        // For loops
        let for_loop = spanned(
            just(Token::For)
                .ignore_then(place.clone())
                .then_ignore(just(Token::In))
                .then(no_struct_comparision.clone())
                .then(block.clone())
                .map(|((place, target), body)| Expr::For {
                    place,
                    target: Box::new(target),
                    body,
                }),
        )
        .boxed();

        // While loops
        let while_loop = spanned(
            just(Token::While)
                .ignore_then(no_struct_comparision.clone())
                .then(block.clone())
                .map(|(condition, body)| Expr::While {
                    condition: Box::new(condition),
                    body,
                }),
        )
        .boxed();

        // loops
        let loop_expr = spanned(just(Token::Loop).ignore_then(block.clone()).map(Expr::Loop)).boxed();

        // if/else
        let if_expr = spanned(
            just(Token::If)
                .ignore_then(no_struct_comparision.clone())
                .then(block.clone())
                .then(just(Token::Else).ignore_then(block.clone()).or_not())
                .map(|((condition, then_branch), else_branch)| Expr::If {
                    condition: Box::new(condition),
                    then_branch,
                    else_branch,
                }),
        )
        .boxed();

        let block_expr = spanned(block.map(Expr::Block));

        choice((
            if_expr,
            while_loop,
            for_loop,
            loop_expr,
            block_expr,
            comparision,
        ))
        .boxed()
    })
}

/// Builds a statement parser from an expression parser
fn stmt_parser<'tokens, 'src: 'tokens, I: TokenInput<'tokens, 'src> + 'tokens>(
    expr: impl TokenParser<'tokens, 'src, I, Spanned<Expr>> + 'tokens,
    stmt: impl TokenParser<'tokens, 'src, I, Spanned<Stmt>> + 'tokens,
) -> impl TokenParser<'tokens, 'src, I, Spanned<Stmt>> {
    // Parse a place expression for assignment targets
    let place = expr
        .clone()
        .try_map(|e, span| {
            expr_to_place(e).map_err(|_| {
                Rich::custom(
                    span,
                    "expected assignable place (identifier or field access)",
                )
            })
        })
        .boxed();

    // Compound assignment: x += 1, obj.field *= 2, etc.
    let compound_assignment = spanned(
        place
            .clone()
            .then(choice((
                just(Token::DivideEquals).to(BinaryOperator::Divide),
                just(Token::MultiplyEquals).to(BinaryOperator::Multiply),
                just(Token::AddEquals).to(BinaryOperator::Add),
                just(Token::MinusEquals).to(BinaryOperator::Subtract),
            )))
            .then(expr.clone())
            .try_map(|((lhs, op), rhs), span| {
                let lhs_expr_node = lhs.node.to_expr().ok_or_else(|| {
                    Rich::custom(
                        span,
                        "expected assignable place (identifier or field access)",
                    )
                })?;
                let lhs_expr = Spanned::new(lhs_expr_node, lhs.span.clone());
                let rhs_span = join_spans(&lhs.span, &rhs.span);
                Ok(Stmt::Assignment {
                    target: lhs,
                    rhs: Spanned::new(
                        Expr::Binary {
                            a: Box::new(lhs_expr),
                            b: Box::new(rhs),
                            operator: op,
                        },
                        rhs_span,
                    ),
                    declaration: false,
                })
            }),
    )
    .boxed();

    // Assignment or let binding: [let] place = expr;
    let binding = spanned(
        just(Token::Let)
            .or_not()
            .then(place.clone())
            .then_ignore(just(Token::Equals))
            .then(expr.clone())
            .map(|((let_token, target), rhs)| Stmt::Assignment {
                target,
                rhs,
                declaration: let_token.is_some(),
            }),
    )
    .boxed();

    // Parse function argument with optional type: x or x: i32
    let function_arg = select! { Token::Ident(id) => id.to_owned() }
        .then(
            just(Token::Colon)
                .ignore_then(select! { Token::Ident(id) => id.to_owned() })
                .or_not(),
        )
        .map(|(name, type_annotation)| {
            if let Some(ty) = type_annotation {
                FunctionArg::with_type(name, ty)
            } else {
                FunctionArg::new(name)
            }
        })
        .boxed();

    let function = spanned(
        just(Token::Fn)
            .ignore_then(select! { Token::Ident(id) => id.to_owned() })
            .then(
                function_arg
                    .separated_by(just(Token::Comma))
                    .allow_trailing()
                    .collect()
                    .delimited_by(just(Token::LParen), just(Token::RParen)),
            )
            .then(
                // Optional return type: -> Type
                just(Token::Arrow)
                    .ignore_then(select! { Token::Ident(id) => id.to_owned() })
                    .or_not(),
            )
            .then(
                block_body(stmt.clone(), expr.clone())
                    .delimited_by(just(Token::LCurly), just(Token::RCurly)),
            )
            .map(
                |(((name, args), return_type), body)| Stmt::FunctionDefinition {
                    name,
                    args,
                    return_type,
                    body,
                },
            ),
    )
    .boxed();

    let struct_stmt = spanned(
        just(Token::Struct)
            .ignore_then(select! { Token::Ident(id) => id.to_owned() })
            .then(
                select! { Token::Ident(id) => id.to_owned() }
                    .then_ignore(just(Token::Colon))
                    .then(select! { Token::Ident(id) => id.to_owned() })
                    .map(|(label, r#type)| MemberDefinition {
                        name: label.to_owned(),
                        r#type,
                    })
                    .separated_by(just(Token::Comma))
                    .collect()
                    .delimited_by(just(Token::LCurly), just(Token::RCurly)),
            )
            .map(|(name, members)| Stmt::StructDefinition { name, members }),
    )
    .boxed();

    let sum_variant = select! { Token::Ident(id) => id.to_owned() }
        .then(
            select! { Token::Ident(id) => id.to_owned() }
                .then_ignore(just(Token::Colon))
                .then(select! { Token::Ident(id) => id.to_owned() })
                .map(|(label, r#type)| MemberDefinition {
                    name: label.to_owned(),
                    r#type,
                })
                .separated_by(just(Token::Comma))
                .collect()
                .delimited_by(just(Token::LCurly), just(Token::RCurly))
                .or_not(),
        )
        .map(|(name, members)| SumMember {
            name,
            members: members.unwrap_or_default(),
        });

    let sum_stmt = spanned(
        just(Token::Enum)
            .ignore_then(select! { Token::Ident(id) => id.to_owned() })
            .then_ignore(just(Token::Equals))
            .then(
                sum_variant
                    .separated_by(just(Token::Pipe))
                    .allow_leading()
                    .collect(),
            )
            .map(|(name, members)| Stmt::SumDefinition { name, members }),
    )
    .boxed();

    let break_stmt = spanned(
        just(Token::Break)
            .ignore_then(expr.clone().or_not())
            .map(|binding| Stmt::Break { binding }),
    )
    .boxed();

    let return_stmt = spanned(
        just(Token::Return)
            .ignore_then(expr.clone())
            .map(Stmt::Return),
    )
    .boxed();

    // Expression as statement — preserve the expression's span on the statement.
    let expr_stmt = expr.map(|e| {
        let span = e.span.clone();
        Spanned::new(Stmt::Expr(e), span)
    });

    let parsed = choice((
        return_stmt,
        sum_stmt,
        function,
        struct_stmt,
        binding,
        break_stmt,
        compound_assignment,
        expr_stmt,
    ));

    // Recover from a malformed statement by skipping tokens until we find a
    // statement terminator (or a closing brace, which ends the enclosing block).
    // The skipped span becomes a `Stmt::Error` node so later passes can keep going.
    parsed
        .recover_with(via_parser(spanned(
            any()
                .and_is(
                    one_of([Token::Semicolon, Token::RCurly, Token::LCurly])
                        .not(),
                )
                .repeated()
                .at_least(1)
                .to(Stmt::Error),
        )))
        .boxed()
}

/// Parses a block of semicolon-separated statements
fn block_parser<'tokens, 'src: 'tokens, I: TokenInput<'tokens, 'src>>()
-> impl TokenParser<'tokens, 'src, I, Vec<Spanned<Stmt>>> {
    let stmt = recursive(|stmt| {
        let expr = expr_parser(stmt.clone());
        stmt_parser(expr, stmt.clone())
    });

    let expr = expr_parser(stmt.clone());

    block_body(stmt, expr)
}

pub fn parse<'src>(
    input: impl TokenInput<'src, 'src>,
) -> ParseResult<Vec<Spanned<Stmt>>, Rich<'src, Token<'src>>> {
    let parser = block_parser();

    parser.parse(input)
}

#[cfg(feature = "rich-errors")]
pub type RichError<'src> = ariadne::Report<'src, (&'src str, std::ops::Range<usize>)>;

#[cfg(feature = "rich-errors")]
pub fn parse_rich<'src>(
    input: impl TokenInput<'src, 'src>,
    value: &'src str,
) -> Result<Vec<Spanned<Stmt>>, Vec<RichError<'src>>> {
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
                    .with_message("Failed to parse".to_string())
                    .finish();

                reports.push(report);
            }

            Err(reports)
        }
    }
}

pub fn tokenise<'a>(input: &'a str) -> impl TokenInput<'a, 'a> {
    Stream::from_iter(lexer::tokenise(input).map(|(span, tok)| (tok, SimpleSpan::from(span))))
        // Tell chumsky to split the (Token, SimpleSpan) stream into its parts so that it can handle the spans for us
        // This involves giving chumsky an 'end of input' span: we just use a zero-width span at the end of the string
        .map((0..input.len()).into(), |(t, s): (_, _)| (t, s))
}

#[cfg(test)]
mod tests {
    use super::*;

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
        ($input:expr) => {{
            let tokens = tokenise($input);

            #[cfg(feature = "rich-errors")]
            {
                match parse_rich(tokens, function!()) {
                    Ok(x) => x,
                    Err(x) => {
                        for rep in x {
                            use ariadne::Source;

                            rep.eprint((function!(), Source::from($input))).unwrap();
                        }
                        panic!("Failed");
                    }
                }
            }
            #[cfg(not(feature = "rich-errors"))]
            parse(tokens).unwrap()
        }};
        ($input:expr => $expected:expr) => {{
            assert_eq!(test_parse!($input), $expected);
        }};
    }

    #[test]
    fn test_parser_single_expr() {
        insta::assert_yaml_snapshot!(test_parse!("1 +   101  "));
    }

    #[test]
    fn test_parser_assignment() {
        insta::assert_yaml_snapshot!(test_parse!("let x = 1"));
        insta::assert_yaml_snapshot!(test_parse!("let x = 1;"));
        insta::assert_yaml_snapshot!(test_parse!("let x = 1;let y = 2;"));
    }

    #[test]
    fn test_parser_dangling_else() {
        insta::assert_yaml_snapshot!(test_parse!("if 1 { 1 } if 2 { 2 } else { 3 }"));
    }

    #[test]
    fn test_block_parse() {
        insta::assert_yaml_snapshot!(test_parse!("{}"));
        insta::assert_yaml_snapshot!(test_parse!("{ 1 }"));
        insta::assert_yaml_snapshot!(test_parse!("{ let x = 1; }"));
    }

    #[test]
    fn test_block_assignment() {
        insta::assert_yaml_snapshot!(test_parse!("let x = {let x = 1; x+=1; x };"));
    }

    #[test]
    fn test_loop_expr() {
        insta::assert_yaml_snapshot!(test_parse!("while 1 { let x = 1; }"));

        insta::assert_yaml_snapshot!(test_parse!("let x = while 1 {}; while 1 {}"));

        insta::assert_yaml_snapshot!(test_parse!(
            "let x = 1;
        loop {
            x += 1;
        }"
        ));

        insta::assert_yaml_snapshot!(test_parse!(
            "let x = 1;
        loop {
            x += 1;
            break x;
        };

        loop {break;}"
        ));
    }

    #[test]
    fn test_parser_multi_while() {
        insta::assert_yaml_snapshot!(test_parse!("while 1 {}; while 1 {}"));
        insta::assert_yaml_snapshot!(test_parse!("while 1 < 2 {}; while 1 {}"));
    }

    #[test]
    fn test_parser_multi_assignment() {
        insta::assert_yaml_snapshot!(test_parse!(
            "let x = 1;
            let y = 1;
            let y = 1;
            x + y;
            x += y;
            x += 1;"
        ));
    }

    #[test]
    fn test_parser_nested_expr() {
        insta::assert_yaml_snapshot!(test_parse!("1 + 2 +   101  "));
    }

    #[test]
    fn test_parser_error() {
        let _tokens = tokenise("1 + ++2 +   101  ");
    }

    #[test]
    fn test_parser_nested_expr_subtract() {
        insta::assert_yaml_snapshot!(test_parse!("1 + 2 -   101  "));
    }

    #[test]
    fn test_parenthesized_expr() {
        insta::assert_yaml_snapshot!(test_parse!("(1 + 2) * 3"));
    }

    #[test]
    fn test_unary_negation() {
        insta::assert_yaml_snapshot!(test_parse!("--5"));
    }

    #[test]
    fn test_complex_arithmetic() {
        insta::assert_yaml_snapshot!(test_parse!("1 + 2 * 3 - 4 / 2"));
    }

    #[test]
    fn test_nested_while_loops() {
        insta::assert_yaml_snapshot!(test_parse!("while 1 { while 2 { let x = 3; } }"));
    }

    #[test]
    fn test_while_with_complex_condition() {
        insta::assert_yaml_snapshot!(test_parse!("while x + 1 { y *= 2; }"));
        insta::assert_yaml_snapshot!(test_parse!(
            "let x = 1;
        while x < 10 {
            x += 1;
        }
        x"
        ));
    }

    #[test]
    fn test_mixed_statements() {
        insta::assert_yaml_snapshot!(test_parse!("let a = 5; a; a += 10; while a { a -= 1; }"));
    }

    #[test]
    fn test_identifiers() {
        insta::assert_yaml_snapshot!(test_parse!("foo + bar * baz"));
    }

    #[test]
    fn test_all_compound_assignments() {
        insta::assert_yaml_snapshot!(test_parse!("x += 1; y -= 2; z *= 3; w /= 4;"));
    }

    #[test]
    fn test_deeply_nested_parens() {
        insta::assert_yaml_snapshot!(test_parse!("((1 + 2) * (3 + 4))"));
    }

    #[test]
    fn test_trailing_semicolons() {
        insta::assert_yaml_snapshot!(test_parse!("1; 2; 3;"));
    }

    #[test]
    fn test_block_expr_no_semicolon() {
        insta::assert_yaml_snapshot!(test_parse!("let x = { 1 + 2 };"));
    }

    #[test]
    fn test_block_expr_standalone() {
        insta::assert_yaml_snapshot!(test_parse!("{ 1 + 2 }"));
    }

    #[test]
    fn test_block_expr_multiple_stmts() {
        insta::assert_yaml_snapshot!(test_parse!("let x = { let y = 1; let z = 2; y + z };"));
    }

    #[test]
    fn test_block_expr_with_semicolon_returns_unit() {
        insta::assert_yaml_snapshot!(test_parse!("let x = { 1 + 2; };"));
    }

    #[test]
    fn test_if_statements() {
        insta::assert_yaml_snapshot!(test_parse!("if true { 1 }"));
        insta::assert_yaml_snapshot!(test_parse!("if true { 1 } else { 2 }"));
    }

    #[test]
    fn test_function_definition_no_args() {
        insta::assert_yaml_snapshot!(test_parse!("fn foo() { 1 }"));
    }

    #[test]
    fn test_function_definition_one_arg() {
        insta::assert_yaml_snapshot!(test_parse!("fn add_one(x) { x + 1 }"));
    }

    #[test]
    fn test_function_definition_multiple_args() {
        insta::assert_yaml_snapshot!(test_parse!("fn add(x, y) { x + y }"));
        insta::assert_yaml_snapshot!(test_parse!("fn sum(a, b, c) { a + b + c }"));
    }

    #[test]
    fn test_function_definition_with_statements() {
        insta::assert_yaml_snapshot!(test_parse!("fn compute(x) { let y = x + 1; y * 2 }"));
    }

    #[test]
    fn test_function_definition_complex_body() {
        insta::assert_yaml_snapshot!(test_parse!(
            "fn factorial(n) { let result = 1; while n > 0 { result *= n; n -= 1; } result }"
        ));
    }

    #[test]
    fn test_multiple_function_definitions() {
        insta::assert_yaml_snapshot!(test_parse!("fn foo() { 1 } fn bar(x) { x + 1 }"));
    }

    #[test]
    fn test_function_with_if_statement() {
        insta::assert_yaml_snapshot!(test_parse!("fn max(a, b) { if a > b { a } else { b } }"));
    }

    #[test]
    fn test_struct_statement() {
        insta::assert_yaml_snapshot!(test_parse!("MyStruct { x: 1 }"));
        insta::assert_yaml_snapshot!(test_parse!("MyStruct { x: 1, y: 2 }"));
    }

    #[test]
    fn test_struct_access_statement() {
        insta::assert_yaml_snapshot!(test_parse!("x.y.z"));
    }

    #[test]
    fn test_struct_access_statement_paren() {
        insta::assert_yaml_snapshot!(test_parse!("(x.y).z"));
    }

    #[test]
    fn test_expr_call_statement() {
        insta::assert_yaml_snapshot!(test_parse!("(x.y.z)()"));
    }

    #[test]
    fn test_simple_function_call() {
        insta::assert_yaml_snapshot!(test_parse!("foo()"));
    }

    #[test]
    fn test_function_call_with_args() {
        insta::assert_yaml_snapshot!(test_parse!("add(1, 2, 3)"));
    }

    #[test]
    fn test_method_call() {
        insta::assert_yaml_snapshot!(test_parse!("obj.method()"));
    }

    #[test]
    fn test_method_call_with_args() {
        insta::assert_yaml_snapshot!(test_parse!("obj.compute(x, y)"));
    }

    #[test]
    fn test_chained_method_calls() {
        insta::assert_yaml_snapshot!(test_parse!("obj.first().second().third()"));
    }

    #[test]
    fn test_mixed_postfix_operations() {
        insta::assert_yaml_snapshot!(test_parse!("obj.field.method(arg).another_field"));
    }

    #[test]
    fn test_function_call_on_expression() {
        insta::assert_yaml_snapshot!(test_parse!("(x + y)(arg1, arg2)"));
    }

    #[test]
    fn test_method_call_with_arithmetic() {
        insta::assert_yaml_snapshot!(test_parse!("obj.getValue() + 5"));
    }

    #[test]
    fn test_nested_field_method_call() {
        insta::assert_yaml_snapshot!(test_parse!("obj.field.process(x.y, a.b())"));
    }

    #[test]
    fn test_field_assignment() {
        insta::assert_yaml_snapshot!(test_parse!("obj.field = 5;"));
    }

    #[test]
    fn test_nested_field_assignment() {
        insta::assert_yaml_snapshot!(test_parse!("obj.inner.field = 10;"));
    }

    #[test]
    fn test_compound_field_assignment() {
        insta::assert_yaml_snapshot!(test_parse!("obj.field += 1;"));
        insta::assert_yaml_snapshot!(test_parse!("obj.field *= 2;"));
    }

    #[test]
    fn test_let_with_identifier() {
        insta::assert_yaml_snapshot!(test_parse!("let x = 5;"));
    }

    #[test]
    fn test_assignment_without_let() {
        insta::assert_yaml_snapshot!(test_parse!("x = 10;"));
    }

    #[test]
    fn test_mixed_assignments() {
        insta::assert_yaml_snapshot!(test_parse!("let obj = Thing { x: 1 }; obj.x = 2; y = 3;"));
    }

    #[test]
    fn test_function_with_type_annotations() {
        insta::assert_yaml_snapshot!(test_parse!("fn add(x: i32, y: i32) { x + y }"));
    }

    #[test]
    fn test_function_with_return_type() {
        insta::assert_yaml_snapshot!(test_parse!("fn add(x: i32, y: i32) -> i32 { x + y }"));
    }

    #[test]
    fn test_function_mixed_typed_untyped() {
        insta::assert_yaml_snapshot!(test_parse!("fn process(x, y: i32, z) { x + y + z }"));
    }

    #[test]
    fn test_function_no_types() {
        insta::assert_yaml_snapshot!(test_parse!("fn add(x, y) { x + y }"));
        insta::assert_yaml_snapshot!(test_parse!(
            "let y = 5;
        fn f(y) { y }
        f(y + 2)"
        ));
        insta::assert_yaml_snapshot!(test_parse!(
            "let y = 5;
            fn f(y) {
                {
                    if true {

                        if y > 20 {
                        y += 4;
                            return y;
                        }
                }
                }
                y += 4;
                f(y + 1)
            }
            f(y + 2)"
        ));
    }

    #[test]
    fn test_function_only_return_type() {
        insta::assert_yaml_snapshot!(test_parse!("fn get_number() -> i32 { 42 }"));
    }

    #[test]
    fn test_function_only_return_type_2() {
        insta::assert_yaml_snapshot!(test_parse!(
            "fn get_number() -> i32 {
            42;
            42
        }"
        ));
    }

    #[test]
    fn test_array_index() {
        insta::assert_yaml_snapshot!(test_parse!("arr[0];"));
        insta::assert_yaml_snapshot!(test_parse!("arr[0] = 1;"));
    }

    #[test]
    fn test_for_loop() {
        insta::assert_yaml_snapshot!(test_parse!("for x in arr {  }"));
    }

    #[test]
    fn test_sum_type() {
        insta::assert_yaml_snapshot!(test_parse!("enum Option = None | Some { item: Value }"));
    }

    #[test]
    fn test_match_basic() {
        insta::assert_yaml_snapshot!(test_parse!(
            "value.match { Some { item: x } => x, None {} => 0 }"
        ));
    }

    #[test]
    fn test_match_chained_after_method() {
        insta::assert_yaml_snapshot!(test_parse!(
            "it.next().match { Some { item } => item, None {} => 0 }"
        ));
    }

    #[test]
    fn test_match_literals_and_wildcard() {
        insta::assert_yaml_snapshot!(test_parse!(
            "n.match { 0 => true, 1 => true, _ => false }"
        ));
    }

    /// Recovery: malformed first statement should yield a Stmt::Error and let the second statement parse.
    #[test]
    fn test_recovery_skips_to_semicolon() {
        let tokens = tokenise("@@@; let x = 1;");
        let (stmts, errors) = parse(tokens).into_output_errors();
        let stmts = stmts.expect("recovery should still produce a partial AST");
        assert!(!errors.is_empty(), "recovery should report at least one error");
        assert_eq!(stmts.len(), 2);
        assert!(matches!(stmts[0].node, Stmt::Error));
        assert!(matches!(stmts[1].node, Stmt::Assignment { .. }));
    }
}
