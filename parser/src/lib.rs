pub use chumsky::error::*;
use chumsky::{input::Stream, prelude::*};
pub use lexer;

use lexer::{Token, TokenisationError};

use ast::*;

mod alias;
use alias::*;

/// Builds a `stmt* expr?` block combinator from the given stmt and expr parsers
fn block_body<'tokens, 'src: 'tokens, I: TokenInput<'tokens, 'src>>(
    stmt: impl TokenParser<'tokens, 'src, I, Stmt> + 'tokens,
    expr: impl TokenParser<'tokens, 'src, I, Expr> + 'tokens,
) -> impl TokenParser<'tokens, 'src, I, Vec<Stmt>> {
    stmt.then_ignore(just(Token::Semicolon).or_not())
        .repeated()
        .collect::<Vec<Stmt>>()
        .then(expr.or_not())
        .map(|(mut stmts, return_expr)| {
            if let Some(return_expr) = return_expr {
                stmts.push(Stmt::Expr(return_expr));
            }
            stmts
        })
        .boxed()
}

enum RecieverType {
    Call,
    Index,
}

/// Builds precedence climbing from an atom parser: unary → postfix → mul/div → add/sub → comparison
fn prec_climb<'tokens, 'src: 'tokens, I: TokenInput<'tokens, 'src> + 'tokens>(
    atom: impl TokenParser<'tokens, 'src, I, Expr> + 'tokens,
    expr: impl TokenParser<'tokens, 'src, I, Expr> + 'tokens,
) -> impl TokenParser<'tokens, 'src, I, Expr> {
    let unary = choice((
        just(Token::Minus).to(UnaryOperator::Negate),
        just(Token::Bang).to(UnaryOperator::Invert),
    ))
    .repeated()
    .foldr(atom, |op, rhs| Expr::unary(rhs, op))
    .boxed();

    let postfix = unary
        .clone()
        .foldl(
            choice((
                // Method call: .method(args)
                just(Token::Dot)
                    .ignore_then(select! { Token::Ident(name) => name.to_owned() })
                    .then(
                        expr.clone()
                            .separated_by(just(Token::Comma))
                            .allow_trailing()
                            .collect::<Vec<Expr>>()
                            .delimited_by(just(Token::LParen), just(Token::RParen)),
                    )
                    .map(|(method, args)| (RecieverType::Call, method, Some(args))),
                // Index access: [expr]
                expr.clone()
                    .delimited_by(just(Token::LSquare), just(Token::RSquare))
                    .map(|expr| (RecieverType::Index, String::new(), Some(vec![expr]))),
                // Field access: .field
                just(Token::Dot)
                    .ignore_then(select! { Token::Ident(name) => name.to_owned() })
                    .map(|field| (RecieverType::Call, field, None)),
                // Function call: (args)
                expr.clone()
                    .separated_by(just(Token::Comma))
                    .allow_trailing()
                    .collect::<Vec<Expr>>()
                    .delimited_by(just(Token::LParen), just(Token::RParen))
                    .map(|args| (RecieverType::Call, String::new(), Some(args))),
            ))
            .repeated(),
            |receiver, (ty, name, args_opt)| {
                if let Some([expr]) = args_opt.as_deref()
                    && matches!(ty, RecieverType::Index)
                {
                    Expr::IndexAccess {
                        reciever: Box::new(receiver),
                        expr: Box::new(expr.clone()),
                    }
                } else if name.is_empty() {
                    Expr::Call(Box::new(receiver), args_opt.unwrap())
                } else if let Some(args) = args_opt {
                    Expr::MethodCall {
                        reciever: Box::new(receiver),
                        method: name,
                        args,
                    }
                } else {
                    Expr::FieldAccess {
                        reciever: Box::new(receiver),
                        accessor: name,
                    }
                }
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
            |lhs, (op, rhs)| Expr::binary(lhs, rhs, op),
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
            |lhs, (op, rhs)| Expr::binary(lhs, rhs, op),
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
            |lhs, (op, rhs)| Expr::binary(lhs, rhs, op),
        )
        .boxed()
}

/// Builds an expression parser that can reference a statement parser for while loop bodies
fn expr_parser<'tokens, 'src: 'tokens, I: TokenInput<'tokens, 'src> + 'tokens>(
    stmt: impl TokenParser<'tokens, 'src, I, Stmt> + 'tokens,
) -> impl TokenParser<'tokens, 'src, I, Expr> {
    recursive(|expr| {
        let struct_init = select! { Token::Ident(name) => name.to_owned() }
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
            .map(|(name, members)| Expr::StructInit { name, members })
            .boxed();

        let literal = select! {
            Token::Float(n) => Expr::Float(ast::OrderedFloat(n)),
            Token::Integer(n) => Expr::Integer(n),
            Token::Ident(n) => Expr::Ident(n.to_owned()),
            Token::True => Expr::Bool(true),
            Token::False => Expr::Bool(false),
        };

        // Atoms: integers, identifiers, parenthesized expressions, etc
        let atom = choice((
            expr.clone()
                .delimited_by(just(Token::LParen), just(Token::RParen)),
            choice((struct_init, literal)),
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
            .try_map(|e, span| match e {
                Expr::Ident(name) => Ok(Place::Ident(name)),
                Expr::IndexAccess { reciever, expr } => Ok(Place::Index {
                    receiver: reciever,
                    index: expr,
                }),
                Expr::FieldAccess { reciever, accessor } => Ok(Place::Field {
                    receiver: reciever,
                    field: accessor,
                }),
                _ => Err(Rich::custom(
                    span,
                    "expected assignable place (identifier or field access)",
                )),
            })
            .boxed();

        // For loops
        let for_loop = just(Token::For)
            .ignore_then(place.clone())
            .then_ignore(just(Token::In))
            .then(no_struct_comparision.clone())
            .then(block.clone())
            .map(|((place, target), body)| Expr::For {
                place,
                target: Box::new(target),
                body,
            })
            .boxed();

        // While loops
        let while_loop = just(Token::While)
            .ignore_then(no_struct_comparision.clone())
            .then(block.clone())
            .map(|(condition, body)| Expr::While {
                condition: Box::new(condition),
                body,
            })
            .boxed();

        // loops
        let loop_expr = just(Token::Loop)
            .ignore_then(block.clone())
            .map(Expr::Loop)
            .boxed();

        // loops
        let if_expr = just(Token::If)
            .ignore_then(no_struct_comparision.clone())
            .then(block.clone())
            .then(just(Token::Else).ignore_then(block.clone()).or_not())
            .map(|((condition, then_branch), else_branch)| Expr::If {
                condition: Box::new(condition),
                then_branch,
                else_branch,
            })
            .boxed();

        choice((
            if_expr,
            while_loop,
            for_loop,
            loop_expr,
            block.map(Expr::Block),
            comparision,
        ))
        .boxed()
    })
}

/// Builds a statement parser from an expression parser
fn stmt_parser<'tokens, 'src: 'tokens, I: TokenInput<'tokens, 'src> + 'tokens>(
    expr: impl TokenParser<'tokens, 'src, I, Expr> + 'tokens,
    stmt: impl TokenParser<'tokens, 'src, I, Stmt> + 'tokens,
) -> impl TokenParser<'tokens, 'src, I, Stmt> {
    // Parse a place expression for assignment targets
    let place = expr
        .clone()
        .try_map(|e, span| match e {
            Expr::Ident(name) => Ok(Place::Ident(name)),
            Expr::IndexAccess { reciever, expr } => Ok(Place::Index {
                receiver: reciever,
                index: expr,
            }),
            Expr::FieldAccess { reciever, accessor } => Ok(Place::Field {
                receiver: reciever,
                field: accessor,
            }),
            _ => Err(Rich::custom(
                span,
                "expected assignable place (identifier or field access)",
            )),
        })
        .boxed();

    // Compound assignment: x += 1, obj.field *= 2, etc.
    let compound_assignment = place
        .clone()
        .then(choice((
            just(Token::DivideEquals).to(BinaryOperator::Divide),
            just(Token::MultiplyEquals).to(BinaryOperator::Multiply),
            just(Token::AddEquals).to(BinaryOperator::Add),
            just(Token::MinusEquals).to(BinaryOperator::Subtract),
        )))
        .then(expr.clone())
        .try_map(|((lhs, op), rhs), span| {
            Ok(Stmt::Assignment {
                target: lhs.clone(),
                rhs: Expr::binary(
                    lhs.to_expr().ok_or_else(|| {
                        Rich::custom(
                            span,
                            "expected assignable place (identifier or field access)",
                        )
                    })?,
                    rhs,
                    op,
                ),
                declaration: false,
            })
        })
        .boxed();

    // Assignment or let binding: [let] place = expr;
    let binding = just(Token::Let)
        .or_not()
        .then(place.clone())
        .then_ignore(just(Token::Equals))
        .then(expr.clone())
        .map(|((let_token, target), rhs)| Stmt::Assignment {
            target,
            rhs,
            declaration: let_token.is_some(),
        })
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

    let function = just(Token::Fn)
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
        )
        .boxed();

    let struct_stmt = just(Token::Struct)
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
        .map(|(name, members)| Stmt::StructDefinition { name, members })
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

    let sum_stmt = just(Token::Sum)
        .ignore_then(select! { Token::Ident(id) => id.to_owned() })
        .then_ignore(just(Token::Equals))
        .then(
            sum_variant
                .separated_by(just(Token::Pipe))
                .allow_leading()
                .collect(),
        )
        .map(|(name, members)| Stmt::SumDefinition { name, members })
        .boxed();

    let break_stmt = just(Token::Break)
        .ignore_then(expr.clone().or_not())
        .map(|binding| Stmt::Break { binding })
        .boxed();

    let return_stmt = just(Token::Return)
        .ignore_then(expr.clone())
        .map(Stmt::Return)
        .boxed();

    // Expression as statement
    let expr_stmt = expr.map(Stmt::Expr).boxed();

    choice((
        return_stmt,
        sum_stmt,
        function,
        struct_stmt,
        binding,
        break_stmt,
        compound_assignment,
        expr_stmt,
    ))
    // .then_ignore(just(Token::Semicolon))
    .boxed()
}

/// Parses a block of semicolon-separated statements
fn block_parser<'tokens, 'src: 'tokens, I: TokenInput<'tokens, 'src>>()
-> impl TokenParser<'tokens, 'src, I, Vec<Stmt>> {
    let stmt = recursive(|stmt| {
        let expr = expr_parser(stmt.clone());
        stmt_parser(expr, stmt.clone())
    });

    let expr = expr_parser(stmt.clone());

    block_body(stmt, expr)
}

pub fn parse<'src>(
    input: impl TokenInput<'src, 'src>,
) -> ParseResult<Vec<Stmt>, Rich<'src, Token<'src>>> {
    let parser = block_parser();

    parser.parse(input)
}

#[cfg(feature = "rich-errors")]
pub type RichError<'src> = ariadne::Report<'src, (&'src str, std::ops::Range<usize>)>;

#[cfg(feature = "rich-errors")]
pub fn parse_rich<'src>(
    input: impl TokenInput<'src, 'src>,
    value: &'src str,
) -> Result<Vec<Stmt>, Vec<RichError<'src>>> {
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

pub fn tokenise<'a>(input: &'a str) -> Result<impl TokenInput<'a, 'a>, TokenisationError<'a>> {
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
            let tokens = tokenise($input).unwrap();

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
        // Block expression without trailing semicolon - should work
        insta::assert_yaml_snapshot!(test_parse!("let x = { 1 + 2 };"));
    }

    #[test]
    fn test_block_expr_standalone() {
        // Standalone block with final expression (no semicolon inside)
        insta::assert_yaml_snapshot!(test_parse!("{ 1 + 2 }"));
    }

    #[test]
    fn test_block_expr_multiple_stmts() {
        // Block with multiple statements and final expression
        insta::assert_yaml_snapshot!(test_parse!("let x = { let y = 1; let z = 2; y + z };"));
    }

    #[test]
    fn test_block_expr_with_semicolon_returns_unit() {
        // Block where final statement has semicolon
        insta::assert_yaml_snapshot!(test_parse!("let x = { 1 + 2; };"));
    }

    #[test]
    fn test_if_statements() {
        // Block where final statement has semicolon
        insta::assert_yaml_snapshot!(test_parse!("if true { 1 }"));
        insta::assert_yaml_snapshot!(test_parse!("if true { 1 } else { 2 }"));
    }

    #[test]
    fn test_function_definition_no_args() {
        // Simple function with no arguments
        insta::assert_yaml_snapshot!(test_parse!("fn foo() { 1 }"));
    }

    #[test]
    fn test_function_definition_one_arg() {
        // Function with one argument
        insta::assert_yaml_snapshot!(test_parse!("fn add_one(x) { x + 1 }"));
    }

    #[test]
    fn test_function_definition_multiple_args() {
        // Function with multiple arguments
        insta::assert_yaml_snapshot!(test_parse!("fn add(x, y) { x + y }"));
        insta::assert_yaml_snapshot!(test_parse!("fn sum(a, b, c) { a + b + c }"));
    }

    #[test]
    fn test_function_definition_with_statements() {
        // Function with multiple statements in body
        insta::assert_yaml_snapshot!(test_parse!("fn compute(x) { let y = x + 1; y * 2 }"));
    }

    #[test]
    fn test_function_definition_complex_body() {
        // Function with control flow and assignments
        insta::assert_yaml_snapshot!(test_parse!(
            "fn factorial(n) { let result = 1; while n > 0 { result *= n; n -= 1; } result }"
        ));
    }

    #[test]
    fn test_multiple_function_definitions() {
        // Multiple function definitions
        insta::assert_yaml_snapshot!(test_parse!("fn foo() { 1 } fn bar(x) { x + 1 }"));
    }

    #[test]
    fn test_function_with_if_statement() {
        // Function containing if statement
        insta::assert_yaml_snapshot!(test_parse!("fn max(a, b) { if a > b { a } else { b } }"));
    }

    #[test]
    fn test_struct_statement() {
        // Function containing if statement
        insta::assert_yaml_snapshot!(test_parse!("MyStruct { x: 1 }"));
        insta::assert_yaml_snapshot!(test_parse!("MyStruct { x: 1, y: 2 }"));
    }

    #[test]
    fn test_struct_access_statement() {
        // Function containing if statement
        insta::assert_yaml_snapshot!(test_parse!("x.y.z"));
    }

    #[test]
    fn test_struct_access_statement_paren() {
        // Function containing if statement
        insta::assert_yaml_snapshot!(test_parse!("(x.y).z"));
    }

    #[test]
    fn test_expr_call_statement() {
        // Function containing if statement
        insta::assert_yaml_snapshot!(test_parse!("(x.y.z)()"));
    }

    #[test]
    fn test_simple_function_call() {
        // Simple function call with no arguments
        insta::assert_yaml_snapshot!(test_parse!("foo()"));
    }

    #[test]
    fn test_function_call_with_args() {
        // Function call with multiple arguments
        insta::assert_yaml_snapshot!(test_parse!("add(1, 2, 3)"));
    }

    #[test]
    fn test_method_call() {
        // Method call with no arguments
        insta::assert_yaml_snapshot!(test_parse!("obj.method()"));
    }

    #[test]
    fn test_method_call_with_args() {
        // Method call with arguments
        insta::assert_yaml_snapshot!(test_parse!("obj.compute(x, y)"));
    }

    #[test]
    fn test_chained_method_calls() {
        // Chained method calls
        insta::assert_yaml_snapshot!(test_parse!("obj.first().second().third()"));
    }

    #[test]
    fn test_mixed_postfix_operations() {
        // Mixed field access, method calls, and function calls
        insta::assert_yaml_snapshot!(test_parse!("obj.field.method(arg).another_field"));
    }

    #[test]
    fn test_function_call_on_expression() {
        // Function call on a complex expression
        insta::assert_yaml_snapshot!(test_parse!("(x + y)(arg1, arg2)"));
    }

    #[test]
    fn test_method_call_with_arithmetic() {
        // Method call result used in arithmetic
        insta::assert_yaml_snapshot!(test_parse!("obj.getValue() + 5"));
    }

    #[test]
    fn test_nested_field_method_call() {
        // Field access followed by method call with nested arguments
        insta::assert_yaml_snapshot!(test_parse!("obj.field.process(x.y, a.b())"));
    }

    #[test]
    fn test_field_assignment() {
        // Simple field assignment
        insta::assert_yaml_snapshot!(test_parse!("obj.field = 5;"));
    }

    #[test]
    fn test_nested_field_assignment() {
        // Nested field assignment
        insta::assert_yaml_snapshot!(test_parse!("obj.inner.field = 10;"));
    }

    #[test]
    fn test_compound_field_assignment() {
        // Compound field assignment
        insta::assert_yaml_snapshot!(test_parse!("obj.field += 1;"));
        insta::assert_yaml_snapshot!(test_parse!("obj.field *= 2;"));
    }

    #[test]
    fn test_let_with_identifier() {
        // Let binding with simple identifier
        insta::assert_yaml_snapshot!(test_parse!("let x = 5;"));
    }

    #[test]
    fn test_assignment_without_let() {
        // Assignment without let
        insta::assert_yaml_snapshot!(test_parse!("x = 10;"));
    }

    #[test]
    fn test_mixed_assignments() {
        // Mix of let, field assignment, and regular assignment
        insta::assert_yaml_snapshot!(test_parse!("let obj = Thing { x: 1 }; obj.x = 2; y = 3;"));
    }

    #[test]
    fn test_function_with_type_annotations() {
        // Function with typed arguments
        insta::assert_yaml_snapshot!(test_parse!("fn add(x: i32, y: i32) { x + y }"));
    }

    #[test]
    fn test_function_with_return_type() {
        // Function with return type annotation
        insta::assert_yaml_snapshot!(test_parse!("fn add(x: i32, y: i32) -> i32 { x + y }"));
    }

    #[test]
    fn test_function_mixed_typed_untyped() {
        // Function with some typed and some untyped arguments
        insta::assert_yaml_snapshot!(test_parse!("fn process(x, y: i32, z) { x + y + z }"));
    }

    #[test]
    fn test_function_no_types() {
        // Function with no type annotations (dynamic)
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
        // Function with only return type annotation
        insta::assert_yaml_snapshot!(test_parse!("fn get_number() -> i32 { 42 }"));
    }

    #[test]
    fn test_function_only_return_type_2() {
        // Function with only return type annotation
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
        insta::assert_yaml_snapshot!(test_parse!("sum Option = None | Some { item: Value }"));
    }

    // #[test]
    // fn test_string_literal() {
    //     // Function with only return type annotation
    //     insta::assert_yaml_snapshot!(test_parse!(
    //         "fn get_number() -> i32 {
    //         42;
    //         42
    //     }"
    //     ));
    // }
}
