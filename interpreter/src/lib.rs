use std::{collections::HashMap, fmt, rc::Rc};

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
    fn eq(&self, _other: &Self) -> bool {
        // TODO FIX
        false
    }
}

impl fmt::Debug for NativeFunction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("NativeFunction").finish()
    }
}

/// Function representation - wrapped in Rc when stored in ExprValue
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum FunctionInner {
    #[cfg_attr(feature = "serde", serde(skip))]
    NativeFunction(NativeFunction),
    InterpFunction {
        args: Vec<String>,
        body: Vec<Stmt>,
    },
}

/// Object data - wrapped in Rc when stored in ExprValue
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ObjectData {
    pub name: String,
    pub members: HashMap<String, ExprValue>,
}

#[derive(Debug, Default, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ExprValue {
    #[default]
    Unit,
    Float(f64),
    Integer(isize),
    Bool(bool),
    Function(Rc<FunctionInner>), // Rc only around the expensive part
    Object(Rc<ObjectData>),      // Rc only around the expensive part
}

impl ExprValue {
    pub fn native_func(func: Rc<dyn Fn(Vec<ExprValue>) -> ExprValue>) -> ExprValue {
        ExprValue::Function(Rc::new(FunctionInner::NativeFunction(NativeFunction(func))))
    }

    pub fn function(args: Vec<String>, body: Vec<Stmt>) -> ExprValue {
        ExprValue::Function(Rc::new(FunctionInner::InterpFunction { args, body }))
    }

    pub fn object(name: String, members: HashMap<String, ExprValue>) -> ExprValue {
        ExprValue::Object(Rc::new(ObjectData { name, members }))
    }
}

impl std::fmt::Display for ExprValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExprValue::Unit => write!(f, "()"),
            ExprValue::Integer(n) => write!(f, "{n}"),
            ExprValue::Bool(n) => write!(f, "{n}"),
            ExprValue::Float(x) => write!(f, "{x}"),
            ExprValue::Object(obj) => write!(f, "{:?}: {:?}", obj.name, obj.members),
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
    pub fn add_root_frame(&mut self) {
        self.push_stack_frame("<root>".into());
    }

    pub fn load_stdlib(&mut self) {
        self.declare(
            "print".to_owned(),
            ExprValue::native_func(Rc::new(|args| {
                println!("{args:?}");

                ExprValue::Unit
            })),
        );
    }

    fn exec_func(
        &mut self,
        call_name: String,
        args: Vec<ExprValue>,
        function: &FunctionInner,
    ) -> Result<ExprValue, WalkingError> {
        match function {
            FunctionInner::NativeFunction(NativeFunction(pointer)) => Ok(pointer(args)),
            FunctionInner::InterpFunction {
                args: arg_labels,
                body,
            } => {
                if arg_labels.len() != args.len() {
                    return Err(WalkingError::ArgumentCountMismatch(
                        arg_labels.len(),
                        args.len(),
                    ));
                }

                let res = self.in_stack_frame(call_name, |this| {
                    for (arg, label) in args.into_iter().zip(arg_labels.iter()) {
                        this.declare(label.clone(), arg);
                    }

                    this.interpret(body.iter())
                });

                self.control_flow_flags.remove(ControlFlowFlags::Return);

                res
            }
        }
    }

    pub fn push_stack_frame(&mut self, label: String) {
        if self.stack_frames.len() > 100 {
            println!("{:?}", self.stack_frames);
            panic!("Stack overflow!")
        }

        self.stack_frames.push(StackFrame {
            label,
            variables: Vec::with_capacity(1),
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

    fn interpret_in_scope<'a>(
        &mut self,
        stmts: impl IntoIterator<Item = &'a Stmt>,
    ) -> Result<ExprValue, WalkingError> {
        self.in_scope(|this| this.interpret(stmts))
    }

    pub fn lookup(&self, name: &str) -> Option<&ExprValue> {
        self.stack_frames.iter().rev().find_map(|frame| {
            frame
                .variables
                .iter()
                .rev()
                .find(|var| var.name == name)
                .map(|var| &var.value)
        })
    }

    pub fn lookup_call(
        &mut self,
        name: &str,
        args: Vec<ExprValue>,
    ) -> Result<ExprValue, WalkingError> {
        let func = self
            .lookup(name)
            .ok_or_else(|| WalkingError::MissingVariable(name.to_string()))?;

        let ExprValue::Function(func) = func.clone() else {
            return Err(WalkingError::InvalidDataType("Function".to_string()));
        };

        self.exec_func(name.to_string(), args, &func)
    }

    pub fn assign(&mut self, name: &str, value: ExprValue) -> Result<(), WalkingError> {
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

    fn eval(&mut self, expr: &Expr) -> Result<ExprValue, WalkingError> {
        use BinaryOperator as BO;
        use Expr as E;
        use ExprValue as EV;

        match expr {
            E::Ident(x) => self
                .lookup(x)
                .cloned()
                .ok_or_else(|| WalkingError::MissingVariable(x.to_string())),
            E::Integer(x) => Ok(EV::Integer(*x)),
            E::Float(x) => Ok(EV::Float(x.into_inner())),
            E::Bool(x) => Ok(EV::Bool(*x)),
            E::Call(reciever, args) => {
                let mut evaled_args = Vec::with_capacity(args.len());
                for arg in args {
                    evaled_args.push(self.eval(arg)?);
                }

                // If receiver is an identifier, use lookup_call for better stack traces
                if let E::Ident(name) = reciever.as_ref() {
                    return self.lookup_call(name, evaled_args);
                }

                // Otherwise evaluate the receiver expression
                let receiver_val = self.eval(reciever)?;
                match receiver_val {
                    EV::Function(ref func) => {
                        self.exec_func("<anonymous>".to_string(), evaled_args, func)
                    }
                    _ => Err(WalkingError::InvalidDataType("Function".to_string())),
                }
            }
            E::Unary { a, operator } => {
                let a = self.eval(a)?;

                match a {
                    EV::Integer(x) => Ok(EV::Integer(-x)),
                    EV::Bool(x) => Ok(EV::Bool(!x)),
                    _ => Err(WalkingError::UnsupportedUnaryOperatorDataTypes(
                        *operator, a,
                    )),
                }
            }
            E::Binary { a, b, operator } => {
                let a = self.eval(a)?;
                let b = self.eval(b)?;

                match (&a, &b) {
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
                    _ => Err(WalkingError::UnsupportedBinaryOperatorDataTypes(
                        *operator, a, b,
                    )),
                }
            }
            E::Block(stmts) => self.interpret_in_scope(stmts),
            E::Loop(stmts) => loop {
                let val = self.interpret_in_scope(stmts)?;

                if !self.control_flow_flags.is_empty() {
                    self.control_flow_flags -= ControlFlowFlags::Break;
                    break Ok(val);
                }
            },
            E::While { condition, body } => loop {
                let cond_val = self.eval(condition)?;
                let EV::Bool(value) = cond_val else {
                    return Err(WalkingError::InvalidDataType("Bool".into()));
                };

                if !value {
                    break Ok(EV::Unit);
                }

                let val = self.interpret_in_scope(body)?;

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
                let cond_val = self.eval(condition)?;
                let EV::Bool(value) = cond_val else {
                    return Err(WalkingError::InvalidDataType("Bool".into()));
                };

                if value {
                    self.interpret_in_scope(then_branch)
                } else if let Some(else_branch) = else_branch {
                    self.interpret_in_scope(else_branch)
                } else {
                    Ok(EV::Unit)
                }
            }
            E::StructInit { name, members } => {
                let mut obj = HashMap::new();

                for member in members {
                    obj.insert(member.name.clone(), self.eval(&member.expr)?);
                }

                Ok(EV::object(name.to_string(), obj))
            }
            E::FieldAccess { reciever, accessor } => {
                let obj = self.eval(reciever)?;

                if let EV::Object(ref obj_data) = obj {
                    if let Some(val) = obj_data.members.get(&*accessor) {
                        Ok(val.clone())
                    } else {
                        Err(WalkingError::MissingField(accessor.clone()))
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
                let mut evaled_args = Vec::with_capacity(args.len());
                for arg in args {
                    evaled_args.push(self.eval(arg)?);
                }

                let receiver_val = self.eval(reciever)?;
                match receiver_val {
                    EV::Object(obj_data) => {
                        let Some(member) = obj_data.members.get(method) else {
                            return Err(WalkingError::MissingField(method.clone()));
                        };

                        let EV::Function(func) = member else {
                            return Err(WalkingError::InvalidDataType("Function".into()));
                        };

                        self.exec_func(method.clone(), evaled_args, func)
                    }
                    _ => Err(WalkingError::InvalidDataType("Object".to_string())),
                }
            }
        }
    }

    pub fn interpret<'a>(
        &mut self,
        stmts: impl IntoIterator<Item = &'a Stmt>,
    ) -> Result<ExprValue, WalkingError> {
        let mut last_expr = ExprValue::Unit;
        for stmt in stmts {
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

                    if *declaration {
                        self.declare(lhs.to_string(), rhs);
                    } else {
                        self.assign(lhs, rhs)?;
                    }
                }
                Stmt::FunctionDefinition { name, args, body } => {
                    self.declare(
                        name.to_string(),
                        ExprValue::function(args.clone(), body.clone()),
                    );
                }
                Stmt::Return(expr) => {
                    self.control_flow_flags |= ControlFlowFlags::Return;
                    return self.eval(expr);
                }
                Stmt::StructDefinition { name, members } => {
                    self.struct_table.insert(name.clone(), members.clone());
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

            let res = interpreter.interpret(&stmts);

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
    fn test_eval_fib() {
        let (_interpreter, res) = test_interp!(
            "
            fn fib(n) {
                if n == 0 { 0 }
                if n == 1 { 1 }

                fib(n - 1) + fib(n - 2)
            }
            fib(5)
            "
        );
        assert_eq!(res, Ok(ExprValue::Unit));
    }

    #[test]
    fn test_eval_block() {
        let (_interpreter, res) = test_interp!("let y = { let x = 1; x += 1; x };");
        assert_eq!(res, Ok(ExprValue::Unit));

        let (_interpreter, res) = test_interp!("x = { let x = 1; x += 1; x };");
        assert_eq!(res, Err(WalkingError::MissingVariable("x".into())));

        let (_interpreter, res) = test_interp!("let x = { let x = 1; x += 1; x }; x");
        assert_eq!(res, Ok(ExprValue::Integer(2)));

        let (_interpreter, res) = test_interp!(
            "
            let x = 1;
            loop {
                x += 1;
                break x;
            }"
        );
        assert_eq!(res, Ok(ExprValue::Integer(2)));

        let (_interpreter, res) = test_interp!("1 < 2");
        assert_eq!(res, Ok(ExprValue::Bool(true)));

        let (_interpreter, res) = test_interp!("1 == 2");
        assert_eq!(res, Ok(ExprValue::Bool(false)));

        let (_interpreter, res) = test_interp!(
            "
            let x = 1;
            while x < 10 {
                x += 1;
            }
            x"
        );
        assert_eq!(res, Ok(ExprValue::Integer(10)));

        let (_interpreter, res) = test_interp!(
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

        let (_interpreter, res) = test_interp!(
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

        let (_interpreter, res) = test_interp!(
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
        let (_interpreter, res) = test_interp!(interpreter, "print(1);print(1);print(1);");
        assert_eq!(res, Ok(ExprValue::Unit));

        let (_interpreter, res) = test_interp!(
            "
            let y = 5;
            fn f(y) { y }
            f(y + 2)"
        );
        assert_eq!(res, Ok(ExprValue::Integer(7)));

        let (_interpreter, res) = test_interp!(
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

        let (_interpreter, res) = test_interp!(
            "
            let y = 5;
            fn f(y) {
                loop {return 1;}
            }
            f(y + 2)"
        );
        assert_eq!(res, Ok(ExprValue::Integer(1)));

        let (_interpreter, res) = test_interp!("struct MyStruct { x: u32 } MyStruct { x: 1 }");
        assert_eq!(
            res,
            Ok(ExprValue::object(
                "MyStruct".into(),
                HashMap::from([("x".into(), ExprValue::Integer(1))])
            ))
        );

        let (_interpreter, res) = test_interp!("struct MyStruct { x: u32 } MyStruct { x: 1 }.x");
        assert_eq!(res, Ok(ExprValue::Integer(1)));
    }

    #[test]
    fn test_eval_main_fn() {
        let (_interpreter, res) = {
            {
                let tokens = tokenise(
                    "fn main() {
                        let y = { let x = 1; x += 1; x };
                    }",
                )
                .unwrap();
                let stmts = parse(tokens).unwrap();
                let mut interpreter = Interpreter::default();
                interpreter.push_stack_frame("root".into());

                let res = interpreter.interpret(&stmts);

                assert_eq!(res, Ok(ExprValue::Unit));

                let res = interpreter.lookup_call("main", vec![]);
                println!("{interpreter:#?}");
                println!("{res:?}");
                (interpreter, res)
            }
        };
        assert_eq!(res, Ok(ExprValue::Unit));
    }
}
