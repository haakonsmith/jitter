use parser::Expr;

#[derive(Debug, thiserror::Error)]
pub enum WalkingError {
    #[error("Unexpected token {0:?}")]
    UnexpectedNode(Expr),
    #[error("Performing this operation on these data types is not supported")]
    UnsupportedDataTypes,
}

#[derive(Debug, Default)]
pub enum ExprValue {
    #[default]
    None,
    Integer(isize),
}
// #[derive(Debug, Default)]
// pub struct ExprEval {
//     binary_a: i64,
//     binary_b: i64,
//     binary_res: i64,
//     // reg1: i64, // ast: Vec<Node>,
// }

// impl ExprValue {
//     fn eval(&mut self, node: Expr) -> Result<Self, WalkingError> {
//         println!("{node:?}");
//         match node {
//             Expr::Integer(x) => Ok(Self::Integer(x)),
//             Expr::Binary { a, b, operator } => {
//                 // self.eval(a)?;
//                 // self.eval(b)?;

//                 self.binary_res = match operator {
//                     parser::BinaryOperator::Subtract => self.binary_a - self.binary_b,
//                     parser::BinaryOperator::Add => todo!(),
//                     parser::BinaryOperator::Multiply => todo!(),
//                     parser::BinaryOperator::Divide => todo!(),
//                 };

//                 // Ok(())
//             }
//             node => Err(WalkingError::UnexpectedNode(node.clone())),
//         }
//     }
// }

pub trait EvalExpr {
    fn eval(self) -> Result<ExprValue, WalkingError>;
}

impl EvalExpr for Expr {
    fn eval(self) -> Result<ExprValue, WalkingError> {
        match self {
            Expr::Integer(x) => Ok(ExprValue::Integer(x)),
            Expr::Binary { a, b, operator } => {
                let a = a.eval()?;
                let b = b.eval()?;

                println!("a: {a:?}, b: {b:?}");

                match (a, b) {
                    (ExprValue::Integer(a), ExprValue::Integer(b)) => {
                        Ok(ExprValue::Integer(match operator {
                            parser::BinaryOperator::Subtract => a - b,
                            parser::BinaryOperator::Add => a + b,
                            parser::BinaryOperator::Multiply => a * b,
                            parser::BinaryOperator::Divide => a / b,
                        }))
                    }
                    _ => Err(WalkingError::UnsupportedDataTypes),
                }
            }
            node => Err(WalkingError::UnexpectedNode(node.clone())),
        }
    }
}

#[cfg(test)]
mod tests {
    use parser::{lexer::tokenise, parse};

    use super::*;

    #[test]
    fn test_eval() {
        let tokens = tokenise("1 + 2 * 4 / 3").unwrap();

        let expr = parse(&tokens).unwrap();

        let res = expr.eval().unwrap();

        println!("{res:?}");
    }
}
