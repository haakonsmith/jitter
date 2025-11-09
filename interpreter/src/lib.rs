use parser::{BinaryOperator, Expr, Stmt};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum WalkingError<'a> {
    #[error("Unexpected token {0:?}")]
    UnexpectedExpr(Expr<'a>),
    #[error("Performing {1} {0:?} {2} is not supported")]
    UnsupportedBinaryOperatorDataTypes(BinaryOperator, ExprValue, ExprValue),
    #[error("Variable '{0}' is not defined")]
    MissingVariable(&'a str),

    #[error("Data type was not {0}")]
    InvalidDataType(String),
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ExprValue {
    #[default]
    Unit,
    Integer(isize),
    Bool(bool),
}

impl std::fmt::Display for ExprValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExprValue::Unit => write!(f, "()"),
            ExprValue::Integer(n) => write!(f, "{n}"),
            ExprValue::Bool(n) => write!(f, "{n}"),
        }
    }
}

#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct StackVariable {
    value: ExprValue,
    name: String,
    scope_depth: usize,
}

#[derive(Debug, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Interpreter {
    pub variables: Vec<StackVariable>,
    pub scope_depth: usize,
    pub break_flag: bool,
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

    fn interpret_in_scope<'a>(
        &mut self,
        stmts: impl IntoIterator<Item = Stmt<'a>>,
    ) -> Result<ExprValue, WalkingError<'a>> {
        self.push_scope();
        let res = self.interpret(stmts);
        self.pop_scope();
        res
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
            E::Bool(x) => Ok(EV::Bool(x)),
            E::Binary { a, b, operator } => {
                let a = self.eval(*a)?;
                let b = self.eval(*b)?;

                match (a, b) {
                    (EV::Integer(a), EV::Integer(b)) => Ok(match operator {
                        BO::Subtract => EV::Integer(a - b),
                        BO::Add => EV::Integer(a + b),
                        BO::Multiply => EV::Integer(a * b),
                        BO::Divide => EV::Integer(a / b),
                        BO::LessThan => EV::Bool(a < b),
                        BO::LessThanOrEqual => EV::Bool(a <= b),
                        BO::GreaterThan => EV::Bool(a > b),
                        BO::GreaterThanOrEqual => EV::Bool(a >= b),
                        BO::Equals => EV::Bool(a == b),
                        BO::NotEquals => EV::Bool(a != b),
                    }),
                    (a, b) => Err(WalkingError::UnsupportedBinaryOperatorDataTypes(
                        operator, a, b,
                    )),
                }
            }
            E::Block(stmts) => self.interpret_in_scope(stmts),
            E::Loop(stmts) => loop {
                let val = self.interpret_in_scope(stmts.clone())?;

                if self.break_flag {
                    self.break_flag = false;
                    break Ok(val);
                }
            },
            E::While { condition, body } => loop {
                let ExprValue::Bool(value) = self.eval(*condition.clone())? else {
                    return Err(WalkingError::InvalidDataType("Bool".into()));
                };

                if value != true {
                    break Ok(EV::Unit);
                }

                let val = self.interpret_in_scope(body.clone())?;

                if self.break_flag {
                    self.break_flag = false;
                    break Ok(val);
                }
            },
            E::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let ExprValue::Bool(value) = self.eval(*condition)? else {
                    return Err(WalkingError::InvalidDataType("Bool".into()));
                };

                if value == true {
                    self.interpret_in_scope(then_branch)
                } else if let Some(else_branch) = else_branch {
                    self.interpret_in_scope(else_branch)
                } else {
                    Ok(ExprValue::Unit)
                }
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
                Stmt::Break { binding } => {
                    self.break_flag = true;
                    return if let Some(binding) = binding {
                        self.eval(binding)
                    } else {
                        Ok(ExprValue::Unit)
                    };
                }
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
            println!("{res:?}");

            (interpreter, res)
        }};
    }

    #[test]
    fn test_eval() {
        insta::assert_ron_snapshot!(test_interp!(
            "let x = (1 + 2) * 4 / 3;
            let y = 2 + 3 * 5;
            let z = x + y;"
        ));
    }

    #[test]
    fn test_eval_block() {
        let (interpreter, res) = test_interp!("let y = { let x = 1; x += 1; x };");
        assert_eq!(res, Ok(ExprValue::Unit));

        let (interpreter, res) = test_interp!("x = { let x = 1; x += 1; x };");
        assert_eq!(res, Err(WalkingError::MissingVariable("x")));

        let (interpreter, res) = test_interp!("let x = { let x = 1; x += 1; x }; x");
        assert_eq!(res, Ok(ExprValue::Integer(2)));

        let (interpreter, res) = test_interp!(
            "
            let x = 1;
            loop {
                x += 1;
                break x;
            }"
        );
        assert_eq!(res, Ok(ExprValue::Integer(2)));

        let (interpreter, res) = test_interp!("1 < 2");
        assert_eq!(res, Ok(ExprValue::Bool(true)));

        let (interpreter, res) = test_interp!("1 == 2");
        assert_eq!(res, Ok(ExprValue::Bool(false)));

        let (interpreter, res) = test_interp!(
            "
            let x = 1;
            while x < 10 {
                x += 1;
            }
            x"
        );
        assert_eq!(res, Ok(ExprValue::Integer(10)));

        let (interpreter, res) = test_interp!(
            "
            let x = 1;
            loop {
                x += 1;

                if x > 10 {
                    break x;
                }
            }"
        );
        assert_eq!(res, Ok(ExprValue::Integer(11)));

        let (interpreter, res) = test_interp!(
            "
            let x = 1;
            loop {
                let y = 1;
                x += 1;

                if x > 10 {
                    break x;
                }
            }
            y"
        );
        assert_eq!(res, Err(WalkingError::MissingVariable("y")));

        let (interpreter, res) = test_interp!(
            "
            let x = 1;
            if x == 1 {
                let y = 1;
            }
            y"
        );
        assert_eq!(res, Err(WalkingError::MissingVariable("y")));
    }
}
