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
