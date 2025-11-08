use std::collections::HashMap;

use parser::{BinaryOperator, Expr, Stmt};

#[derive(Debug, thiserror::Error)]
pub enum WalkingError<'a> {
    #[error("Unexpected token {0:?}")]
    UnexpectedExpr(Expr<'a>),
    #[error("Performing this operation on these data types is not supported")]
    UnsupportedDataTypes,
    #[error("Variable '{0}' is not defined")]
    MissingVariable(&'a str),
}

#[derive(Debug, Default, Clone)]
pub enum ExprValue {
    #[default]
    None,
    Integer(isize),
}

impl std::fmt::Display for ExprValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExprValue::None => write!(f, "None"),
            ExprValue::Integer(n) => write!(f, "{}", n),
        }
    }
}

pub trait EvalExpr<'a> {
    fn eval(self, lookup: &HashMap<String, ExprValue>) -> Result<ExprValue, WalkingError<'a>>;
}

impl<'a> EvalExpr<'a> for Expr<'a> {
    fn eval(self, lookup: &HashMap<String, ExprValue>) -> Result<ExprValue, WalkingError<'a>> {
        use BinaryOperator as BO;
        use ExprValue as EV;

        match self {
            Self::Ident(x) => Ok(lookup
                .get(x)
                .cloned()
                .ok_or_else(|| WalkingError::MissingVariable(x))?),
            Self::Integer(x) => Ok(EV::Integer(x)),
            Self::Binary { a, b, operator } => {
                let a = a.eval(lookup)?;
                let b = b.eval(lookup)?;

                match (a, b) {
                    (EV::Integer(a), EV::Integer(b)) => Ok(EV::Integer(match operator {
                        BO::Subtract => a - b,
                        BO::Add => a + b,
                        BO::Multiply => a * b,
                        BO::Divide => a / b,
                    })),
                    _ => Err(WalkingError::UnsupportedDataTypes),
                }
            }
            node => Err(WalkingError::UnexpectedExpr(node.clone())),
        }
    }
}

#[derive(Debug, Default)]
pub struct Interpreter {
    variables: HashMap<String, ExprValue>,
}

impl Interpreter {
    // pub fn interpret_str<'a>(string: &'a str) -> Result<(), WalkingError<'a>> {
    //     let tokens = parser::lexer::tokenise(string).unwrap();
    //     let stmts = parser::parse(&tokens).unwrap();
    // }

    pub fn interpret<'a>(
        &mut self,
        stmts: impl IntoIterator<Item = Stmt<'a>>,
    ) -> Result<(), WalkingError<'a>> {
        for stmt in stmts {
            match stmt {
                Stmt::Expr(expr) => {
                    let x = expr.eval(&self.variables)?;
                    println!("{x}");
                }
                Stmt::Assignment { lhs, rhs } => {
                    self.variables
                        .insert(lhs.to_owned(), rhs.eval(&self.variables)?);
                }
            };
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use parser::{parse, tokenise};

    use super::*;

    #[test]
    fn test_eval() {
        let tokens = tokenise(
            "let x = (1 + 2) * 4 / 3;
            let y = 2 + 3 * 5;
            let z = x + y;",
        )
        .unwrap();

        let stmts = parse(tokens).unwrap();

        let mut interpreter = Interpreter::default();

        interpreter.interpret(stmts).unwrap();

        println!("{interpreter:#?}");
    }
}
