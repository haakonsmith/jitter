use std::{
    borrow::{Borrow as _, Cow},
    collections::HashMap,
    fmt,
    rc::Rc,
};

use ast::{BinaryOperator, Expr, MemberDefinition, Stmt, UnaryOperator};
use enumset::EnumSet;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum WalkingError {
    #[error("Unexpected expression {0:?}")]
    UnexpectedExpr(Expr),
    #[error("Performing {1} {0:?} {2} is not supported")]
    UnsupportedBinaryOperatorDataTypes(BinaryOperator, ExprValue, ExprValue),
    #[error("Performing {1} {0:?} is not supported")]
    UnsupportedUnaryOperatorDataTypes(UnaryOperator, ExprValue),
    #[error("Variable '{0}' is not defined")]
    MissingVariable(String),
    #[error("Symbol '{0}' is not defined")]
    MissingSymbol(String),
    #[error("Expected {0} args, got {1}")]
    ArgumentCountMismatch(usize, usize),

    #[error("Data type was not {0}")]
    InvalidDataType(String),

    #[error("Field was not found {0}")]
    MissingField(String),
}

#[derive(Clone)]
pub struct NativeFunction(Rc<dyn Fn(Vec<ExprValue>) -> ExprValue>);

impl PartialEq for NativeFunction {
    fn eq(&self, other: &Self) -> bool {
        // TODO FIX
        false
    }
}

impl fmt::Debug for NativeFunction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("NativeFunction").finish()
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Function {
    #[cfg_attr(feature = "serde", serde(skip))]
    NativeFunction(NativeFunction),
    InterpFunction {
        args: Vec<String>,
        body: Vec<Stmt>,
    },
}

#[derive(Debug, Default, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ExprValue {
    #[default]
    Unit,
    Float(f64),
    Integer(isize),
    Bool(bool),
    Function(Function),
    Object {
        name: String,
        members: HashMap<String, Box<ExprValue>>,
    },
}

impl ExprValue {
    pub fn native_func(func: Rc<dyn Fn(Vec<ExprValue>) -> ExprValue>) -> ExprValue {
        ExprValue::Function(Function::NativeFunction(NativeFunction(func)))
    }
}

impl std::fmt::Display for ExprValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExprValue::Unit => write!(f, "()"),
            ExprValue::Integer(n) => write!(f, "{n}"),
            ExprValue::Bool(n) => write!(f, "{n}"),
            ExprValue::Float(x) => write!(f, "{x}"),
            ExprValue::Object { members, name } => write!(f, "{name:?}: {members:?}"),
            ExprValue::Function(function) => {
                write!(f, "{function:?}")
            }
        }
    }
}

/// This type hold flag information for breaking control flow in the interpreter
#[derive(Debug, enumset::EnumSetType)]

pub enum ControlFlowFlags {
    Return,
    Break,
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct StackVariable {
    value: ExprValue,
    name: String,
    scope_depth: usize,
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct StackFrame {
    pub label: String,
    pub variables: Vec<StackVariable>,
}

#[derive(Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Interpreter {
    pub stack_frames: Vec<StackFrame>,
    #[serde(skip)]
    pub struct_table: HashMap<String, Vec<MemberDefinition>>,
    pub scope_depth: usize,
    pub control_flow_flags: EnumSet<ControlFlowFlags>,
}

impl fmt::Debug for Interpreter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> Result<(), fmt::Error> {
        #[derive(Debug)]
        #[allow(dead_code)]
        struct InnerInterpreter<'a> {
            stack_frames: &'a Vec<StackFrame>,
            scope_depth: &'a usize,
            control_flow_flags: &'a EnumSet<ControlFlowFlags>,
        }

        let Self {
            scope_depth,
            control_flow_flags,
            stack_frames,
            struct_table: _,
        } = self;

        // per Chayim Friedman’s suggestion
        fmt::Debug::fmt(
            &InnerInterpreter {
                scope_depth,
                control_flow_flags,
                stack_frames,
            },
            f,
        )
    }
}

impl Interpreter {
    fn exec_func(
        &mut self,
        args: Vec<ExprValue>,
        function: Function, // arg_labels: Vec<String>,
                            // body: Vec<Stmt>,
    ) -> Result<ExprValue, WalkingError> {
        match function {
            Function::NativeFunction(NativeFunction(pointer)) => Ok(pointer(args)),
            Function::InterpFunction {
                args: arg_labels,
                body,
            } => {
                let arg_labels = arg_labels.clone();
                let body = body.clone();

                if arg_labels.len() != args.len() {
                    return Err(WalkingError::ArgumentCountMismatch(
                        arg_labels.len(),
                        args.len(),
                    ));
                }

                let res = self.in_stack_frame("Anonymous function".to_string(), |this| {
                    for (arg, label) in args.into_iter().zip(arg_labels) {
                        this.declare((*label).to_owned(), arg);
                    }

                    this.interpret(body)
                });

                self.control_flow_flags.remove(ControlFlowFlags::Return);

                res
            }
        }
        // let arg_labels = arg_labels.clone();
        // let body = body.clone();

        // if arg_labels.len() != args.len() {
        //     return Err(WalkingError::ArgumentCountMismatch(
        //         arg_labels.len(),
        //         args.len(),
        //     ));
        // }

        // let res = self.in_stack_frame("Anonymous function".to_string(), |this| {
        //     for (arg, label) in args.into_iter().zip(arg_labels) {
        //         this.declare((*label).to_owned(), arg);
        //     }

        //     this.interpret(body)
        // });

        // self.control_flow_flags.remove(ControlFlowFlags::Return);

        // res
    }

    // fn call_symbol(
    //     &mut self,
    //     symbol: &str,
    //     args: Vec<ExprValue>,
    // ) -> Result<ExprValue, WalkingError> {
    //     let symbol_obj = self
    //         .symbol_table
    //         .get(symbol)
    //         .ok_or_else(|| WalkingError::MissingSymbol(symbol.to_owned()))?;

    //     match symbol_obj {
    //         Symbol::NativeFunction(pointer) => Ok(pointer(args)),
    //         Symbol::InterpFunction {
    //             args: arg_labels,
    //             body,
    //         } => {
    //             let arg_labels = arg_labels.clone();
    //             let body = body.clone();

    //             if arg_labels.len() != args.len() {
    //                 return Err(WalkingError::ArgumentCountMismatch(
    //                     arg_labels.len(),
    //                     args.len(),
    //                 ));
    //             }

    //             let res = self.in_stack_frame(symbol.to_owned(), |this| {
    //                 for (arg, label) in args.into_iter().zip(arg_labels) {
    //                     this.declare((*label).to_owned(), arg);
    //                 }

    //                 this.interpret(body)
    //             });

    //             self.control_flow_flags.remove(ControlFlowFlags::Return);

    //             res
    //         }
    //     }
    // }

    pub fn push_stack_frame(&mut self, label: String) {
        if self.stack_frames.len() > 100 {
            panic!("Stack overflow!")
        }

        self.stack_frames.push(StackFrame {
            label,
            variables: vec![],
        });
    }

    fn pop_stack_frame(&mut self) {
        self.stack_frames.pop();
    }

    fn push_scope(&mut self) {
        self.scope_depth += 1;
    }

    fn pop_scope(&mut self) {
        let Some(frame) = self.stack_frames.last_mut() else {
            return;
        };

        let index = frame.variables.iter().enumerate().find_map(|(i, v)| {
            if v.scope_depth == self.scope_depth {
                Some(i)
            } else {
                None
            }
        });

        if let Some(index) = index {
            frame.variables.drain(index..);
        }

        self.scope_depth -= 1;
    }

    fn in_stack_frame(
        &mut self,
        label: String,
        callback: impl FnOnce(&mut Self) -> Result<ExprValue, WalkingError>,
    ) -> Result<ExprValue, WalkingError> {
        self.push_stack_frame(label);
        let res = callback(self);
        self.pop_stack_frame();
        res
    }

    fn in_scope(
        &mut self,
        callback: impl FnOnce(&mut Self) -> Result<ExprValue, WalkingError>,
    ) -> Result<ExprValue, WalkingError> {
        self.push_scope();
        let res = callback(self);
        self.pop_scope();
        res
    }

    fn interpret_in_scope(
        &mut self,
        stmts: impl IntoIterator<Item = Stmt>,
    ) -> Result<ExprValue, WalkingError> {
        self.in_scope(|this| this.interpret(stmts))
    }

    pub fn lookup(&self, name: &str) -> Option<&ExprValue> {
        self.stack_frames
            .iter()
            .rev() // Start from top of stack
            .find_map(|frame| {
                frame
                    .variables
                    .iter()
                    .rev()
                    .find(|var| var.name == name)
                    .map(|var| &var.value)
            })

        // self.stack_frames
        //     .last()?
        //     .variables
        //     .iter()
        //     .rev()
        //     .find(|var| var.name == name)
        //     .map(|var| &var.value)
    }

    pub fn assign<'b>(&mut self, name: &'b str, value: ExprValue) -> Result<(), WalkingError> {
        let var = self
            .stack_frames
            .last_mut()
            .and_then(|e| e.variables.iter_mut().rev().find(|var| var.name == name))
            .ok_or_else(|| WalkingError::MissingVariable(name.to_owned()))?;

        var.value = value;

        Ok(())
    }

    pub fn declare(&mut self, name: String, value: ExprValue) {
        let Some(frame) = self.stack_frames.last_mut() else {
            eprintln!("Warning missing stack frame, failed to declare");
            return;
        };

        frame.variables.push(StackVariable {
            value,
            name,
            scope_depth: self.scope_depth,
        });
    }

    fn eval(&mut self, expr: Expr) -> Result<ExprValue, WalkingError> {
        use BinaryOperator as BO;
        use Expr as E;
        use ExprValue as EV;

        match expr {
            E::Ident(x) => Ok(self
                .lookup(&x)
                .cloned()
                .ok_or_else(|| WalkingError::MissingVariable(x.to_string()))?),
            E::Integer(x) => Ok(EV::Integer(x)),
            E::Float(x) => Ok(EV::Float(x)),
            E::Bool(x) => Ok(EV::Bool(x)),
            E::Call(reciever, args) => {
                let mut evaled_args = vec![];
                for arg in args {
                    evaled_args.push(self.eval(arg)?);
                }

                let x = match self.eval(*reciever)? {
                    EV::Function(function) => self.exec_func(evaled_args, function)?,
                    x => return Err(WalkingError::InvalidDataType("Function".to_string())),
                };

                Ok(x)
            }
            E::Unary { a, operator } => {
                let a = self.eval(*a)?;

                match a {
                    EV::Integer(x) => Ok(EV::Integer(-x)),
                    EV::Bool(x) => Ok(EV::Bool(!x)),
                    a => Err(WalkingError::UnsupportedUnaryOperatorDataTypes(operator, a)),
                }
            }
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
                    (EV::Float(a), EV::Float(b)) => Ok(match operator {
                        BO::Subtract => EV::Float(a - b),
                        BO::Add => EV::Float(a + b),
                        BO::Multiply => EV::Float(a * b),
                        BO::Divide => EV::Float(a / b),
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

                if !self.control_flow_flags.is_empty() {
                    self.control_flow_flags -= ControlFlowFlags::Break;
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

                if !self.control_flow_flags.is_empty() {
                    self.control_flow_flags -= ControlFlowFlags::Break;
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
            E::StructInit { name, members } => {
                let mut obj = HashMap::new();

                for member in members {
                    obj.insert(member.name, Box::new(self.eval(member.expr)?));
                }

                Ok(EV::Object { members: obj, name })
            }
            E::FieldAccess { reciever, accessor } => {
                let obj = self.eval(*reciever)?;

                if let EV::Object { name: _, members } = obj {
                    if let Some(val) = members.get(&accessor) {
                        Ok(*val.clone())
                    } else {
                        Err(WalkingError::MissingField(accessor))
                    }
                } else {
                    Err(WalkingError::InvalidDataType("Object".into()))
                }
            }
            E::MethodCall {
                reciever,
                method,
                args,
            } => {
                let mut evaled_args = vec![];
                for arg in args {
                    evaled_args.push(self.eval(arg)?);
                }

                let x = match self.eval(*reciever)? {
                    EV::Object { members, .. } => {
                        let Some(member) = members.get(&method) else {
                            return Err(WalkingError::MissingField(method));
                        };

                        let ExprValue::Function(function) = *member.clone() else {
                            return Err(WalkingError::InvalidDataType("Function".into()));
                        };

                        self.exec_func(evaled_args, function.clone())?
                    }
                    x => return Err(WalkingError::InvalidDataType("Object".to_string())),
                };

                Ok(x)
            }
        }
    }

    pub fn interpret(
        &mut self,
        stmts: impl IntoIterator<Item = Stmt>,
    ) -> Result<ExprValue, WalkingError> {
        let mut last_expr = ExprValue::Unit;
        for stmt in stmts {
            // If the return flag is set, we just exit
            if self.control_flow_flags.contains(ControlFlowFlags::Return) {
                break;
            }

            match stmt {
                Stmt::Break { binding } => {
                    self.control_flow_flags |= ControlFlowFlags::Break;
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
                        self.declare(lhs.to_string(), rhs);
                    } else {
                        self.assign(&lhs, rhs)?;
                    }
                }
                Stmt::FunctionDefinition { name, args, body } => {
                    self.declare(
                        name.to_string(),
                        ExprValue::Function(Function::InterpFunction { args, body }),
                    );
                    // self.symbol_table
                    //     .insert(name.to_string(), Symbol::InterpFunction { args, body });
                }
                Stmt::Return(expr) => {
                    self.control_flow_flags |= ControlFlowFlags::Return;
                    return self.eval(expr);
                }
                Stmt::StructDefinition { name, members } => {
                    self.struct_table.insert(name, members);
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
        ($interp:expr, $input:expr) => {{
            let tokens = tokenise($input).unwrap();

            let stmts = parse(tokens).unwrap();

            let mut interpreter = $interp;
            interpreter.push_stack_frame("root".into());

            let res = interpreter.interpret(stmts);

            println!("{interpreter:#?}");
            println!("{res:?}");

            (interpreter, res)
        }};
        ($input:expr) => {{ test_interp!(Interpreter::default(), $input) }};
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
        assert_eq!(res, Err(WalkingError::MissingVariable("x".into())));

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
        assert_eq!(res, Err(WalkingError::MissingVariable("y".into())));

        let (interpreter, res) = test_interp!(
            "
            let x = 1;
            if x == 1 {
                let y = 1;
            }
            y"
        );
        assert_eq!(res, Err(WalkingError::MissingVariable("y".into())));

        let mut interpreter = Interpreter::default();
        interpreter.push_stack_frame("Root".into());
        interpreter.declare(
            "print".to_owned(),
            ExprValue::native_func(Rc::new(|args| {
                println!("{args:?}");

                ExprValue::Unit
            })),
        );
        println!("{interpreter:?}");
        let (interpreter, res) = test_interp!(interpreter, "print(1);print(1);print(1);");
        assert_eq!(res, Ok(ExprValue::Unit));

        let (interpreter, res) = test_interp!(
            "
            let y = 5;
            fn f(y) { y }
            f(y + 2)"
        );
        assert_eq!(res, Ok(ExprValue::Integer(7)));

        let (interpreter, res) = test_interp!(
            "
            let y = 5;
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
        );
        assert_eq!(res, Ok(ExprValue::Integer(26)));

        let (interpreter, res) = test_interp!(
            "
            let y = 5;
            fn f(y) {
                loop {return 1;}
            }
            f(y + 2)"
        );
        assert_eq!(res, Ok(ExprValue::Integer(1)));

        let (interpreter, res) = test_interp!("struct MyStruct { x: u32 } MyStruct { x: 1 }");
        assert_eq!(
            res,
            Ok(ExprValue::Object {
                name: "MyStruct".into(),
                members: HashMap::from([("x".into(), Box::new(ExprValue::Integer(1)))])
            })
        );
        assert_eq!(
            interpreter.struct_table.get("MyStruct"),
            Some(&vec![MemberDefinition {
                name: "x".into(),
                r#type: "u32".into()
            }])
        );

        let (interpreter, res) = test_interp!("struct MyStruct { x: u32 } MyStruct { x: 1 }.x");
        assert_eq!(res, Ok(ExprValue::Integer(1)));
    }

    #[test]
    fn test_eval_main_fn() {
        let (interpreter, res) = {
            {
                let tokens = tokenise(
                    "fn main() {
                        let y = { let x = 1; x += 1; x };
                    }",
                )
                .unwrap();
                let stmts = parse(tokens).unwrap();
                let mut interpreter = Interpreter::default();

                let res = interpreter.interpret(stmts);

                assert_eq!(res, Ok(ExprValue::Unit));

                let ExprValue::Function(func) = interpreter.lookup("main").unwrap() else {
                    panic!("Test")
                };

                let res = interpreter.exec_func(vec![], func.clone());
                println!("{interpreter:#?}");
                println!("{res:?}");
                (interpreter, res)
            }
        };
        assert_eq!(res, Ok(ExprValue::Unit));
    }
}
