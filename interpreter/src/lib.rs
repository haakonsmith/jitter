use std::collections::HashMap;

use parser::{BinaryOperator, Expr, Stmt};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum WalkingError<'a> {
    #[error("Unexpected token {0:?}")]
    UnexpectedExpr(Expr<'a>),
    #[error("Performing this operation on these data types is not supported")]
    UnsupportedDataTypes,
    #[error("Variable '{0}' is not defined")]
    MissingVariable(&'a str),
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum ExprValue {
    #[default]
    Unit,
    Integer(isize),
}

impl std::fmt::Display for ExprValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExprValue::Unit => write!(f, "()"),
            ExprValue::Integer(n) => write!(f, "{}", n),
        }
    }
}

#[derive(Debug)]
pub struct StackVariable {
    value: ExprValue,
    name: String,
    scope_depth: usize,
}

// #[derive(Debug)]
// pub struct Scope {
//     depth: usize,
// }

#[derive(Debug, Default)]
pub struct Interpreter {
    variables: Vec<StackVariable>,
    scope_depth: usize,
    // scope_stack: Vec<Scope>,
}

impl Interpreter {
    fn push_scope(&mut self) {
        self.scope_depth += 1;
    }

    fn pop_scope(&mut self) {
        let index = self.variables.iter().enumerate().find_map(|(i, v)| {
            if v.scope_depth == self.scope_depth {
                Some(i)
            } else {
                None
            }
        });

        if let Some(index) = index {
            self.variables.drain(index..);
        }

        self.scope_depth -= 1;
    }

    fn eval<'a>(&mut self, expr: Expr<'a>) -> Result<ExprValue, WalkingError<'a>> {
        use BinaryOperator as BO;
        use Expr as E;
        use ExprValue as EV;

        match expr {
            E::Ident(x) => Ok(self
                .variables
                .iter()
                .find(|var| var.name == x)
                .map(|e| &e.value)
                .cloned()
                .ok_or_else(|| WalkingError::MissingVariable(x))?),
            E::Integer(x) => Ok(EV::Integer(x)),
            E::Binary { a, b, operator } => {
                let a = self.eval(*a)?;
                let b = self.eval(*b)?;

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
            E::Block(stmts) => {
                self.push_scope();
                let res = self.interpret(stmts);
                self.pop_scope();
                res
            }
            node => Err(WalkingError::UnexpectedExpr(node.clone())),
        }
    }

    pub fn interpret<'a>(
        &mut self,
        stmts: impl IntoIterator<Item = Stmt<'a>>,
    ) -> Result<ExprValue, WalkingError<'a>> {
        let mut last_expr = ExprValue::Unit;
        for stmt in stmts {
            match stmt {
                Stmt::Expr(expr) => last_expr = self.eval(expr)?,
                Stmt::Assignment {
                    lhs,
                    rhs,
                    declaration,
                } => {
                    let rhs = self.eval(rhs)?;

                    if declaration {
                        self.variables.push(StackVariable {
                            name: lhs.to_owned(),
                            value: rhs,
                            scope_depth: self.scope_depth,
                        });
                    } else {
                        let var = self
                            .variables
                            .iter_mut()
                            .find(|var| var.name == lhs)
                            .ok_or_else(|| WalkingError::MissingVariable(lhs))?;

                        var.value = rhs;
                    }
                }
            };
        }

        Ok(last_expr)
    }
}

#[cfg(test)]
mod tests {
    use parser::{parse, tokenise};

    use super::*;

    macro_rules! test_interp {
        ($input:expr) => {{
            let tokens = tokenise($input).unwrap();

            let stmts = parse(tokens).unwrap();

            let mut interpreter = Interpreter::default();

            let res = interpreter.interpret(stmts);

            println!("{interpreter:#?}");
            println!("{res:#?}");

            (interpreter, res)
        }};
    }

    #[test]
    fn test_eval() {
        let (interpreter, res) = test_interp!(
            "let x = (1 + 2) * 4 / 3;
            let y = 2 + 3 * 5;
            let z = x + y;"
        );
        assert_eq!(res, Ok(ExprValue::Unit));
    }

    #[test]
    fn test_eval_block() {
        let (interpreter, res) = test_interp!("let y = { let x = 1; x += 1; x };");
        assert_eq!(res, Ok(ExprValue::Unit));

        let (interpreter, res) = test_interp!("x = { let x = 1; x += 1; x };");
        assert_eq!(res, Err(WalkingError::MissingVariable("x")));

        let (interpreter, res) = test_interp!("let x = { let x = 1; x += 1; x }; x");
        assert_eq!(res, Ok(ExprValue::Integer(2)));

        // interpreter.variables.get("x");
    }
}
