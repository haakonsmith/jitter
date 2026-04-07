use std::{
    collections::{BTreeMap, HashMap},
    fmt,
    rc::Rc,
};

use ast::{
    AssignmentTarget, BinaryOperator, Expr, LValue, MemberDefinition, Pattern, Stmt, UnaryOperator,
};
use enumset::EnumSet;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use string_interner::{DefaultBackend, StringInterner, symbol::SymbolU32};

pub type Symbol = SymbolU32;
pub type Interner = StringInterner<DefaultBackend, Symbol>;

#[derive(Debug, thiserror::Error, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum WalkingError {
    #[error("Unexpected expression {0:?}")]
    UnexpectedExpr(Expr),
    #[error("Performing {1} {0:?} {2} is not supported")]
    UnsupportedBinaryOperatorDataTypes(BinaryOperator, ExprValue, ExprValue),
    #[error("Performing {1} {0:?} is not supported")]
    UnsupportedUnaryOperatorDataTypes(UnaryOperator, ExprValue),
    #[error("Variable '{0:?}' is not defined")]
    MissingVariable(String),
    #[error("Symbol '{0:?}' is not defined")]
    MissingSymbol(Symbol),
    #[error("Function '{0:?}' is not defined")]
    MissingFunction(String),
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
        args: Vec<Symbol>,
        body: Vec<Stmt>,
    },
}

/// Object data - wrapped in Rc when stored in ExprValue
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ObjectData {
    pub name: String,
    pub members: BTreeMap<String, ExprValue>,
}

#[derive(Debug, Default, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ExprValue {
    #[default]
    Unit,
    Float(f64),
    Integer(isize),
    String(String),
    Bool(bool),
    Function(Rc<FunctionInner>),
    Object(Rc<ObjectData>),
}

impl ExprValue {
    pub fn native_func(func: Rc<dyn Fn(Vec<ExprValue>) -> ExprValue>) -> ExprValue {
        ExprValue::Function(Rc::new(FunctionInner::NativeFunction(NativeFunction(func))))
    }

    pub fn function(args: Vec<Symbol>, body: Vec<Stmt>) -> ExprValue {
        ExprValue::Function(Rc::new(FunctionInner::InterpFunction { args, body }))
    }

    pub fn object(name: String, members: BTreeMap<String, ExprValue>) -> ExprValue {
        ExprValue::Object(Rc::new(ObjectData { name, members }))
    }

    /// Extract a boolean value or return an error
    pub fn as_bool(&self) -> Result<bool, WalkingError> {
        match self {
            ExprValue::Bool(b) => Ok(*b),
            _ => Err(WalkingError::InvalidDataType("Bool".to_string())),
        }
    }

    /// Extract a function or return an error
    pub fn as_function(&self) -> Result<&Rc<FunctionInner>, WalkingError> {
        match self {
            ExprValue::Function(f) => Ok(f),
            _ => Err(WalkingError::InvalidDataType("Function".to_string())),
        }
    }

    pub fn as_str(&self) -> Result<&str, WalkingError> {
        match self {
            ExprValue::String(s) => Ok(s.as_str()),
            _ => Err(WalkingError::InvalidDataType("String".to_string())),
        }
    }

    /// Extract an object or return an error
    pub fn as_object(&self) -> Result<&Rc<ObjectData>, WalkingError> {
        match self {
            ExprValue::Object(obj) => Ok(obj),
            _ => Err(WalkingError::InvalidDataType("Object".to_string())),
        }
    }
}

impl std::fmt::Display for ExprValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExprValue::Unit => write!(f, "()"),
            ExprValue::String(s) => write!(f, "\"{s}\""),
            ExprValue::Integer(n) => write!(f, "{n}"),
            ExprValue::Bool(n) => write!(f, "{n}"),
            ExprValue::Float(x) => write!(f, "{x}"),
            ExprValue::Object(obj) => {
                write!(f, "{}: {{ ", obj.name)?;
                let mut members = obj.members.iter().peekable();
                while let Some((key, value)) = members.next() {
                    if members.peek().is_some() {
                        write!(f, "{}: {}, ", key, value)?;
                    } else {
                        write!(f, "{}: {}", key, value)?;
                    }
                }
                write!(f, " }}")
            }
            ExprValue::Function(function) => match function.as_ref() {
                FunctionInner::NativeFunction(_) => {
                    write!(f, "<native function>")
                }
                FunctionInner::InterpFunction { args, body: _ } => {
                    write!(f, "<interp function> ({})", args.len())
                }
            },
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
    symbol: Symbol,
    scope_depth: usize,
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct StackFrame {
    pub symbol: Symbol,
    pub variables: Vec<StackVariable>,
}

#[derive(Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Interpreter {
    #[serde(skip)]
    interner: StringInterner<DefaultBackend>,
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
            interner: _,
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

pub struct StackFormatter<'a>(&'a Interpreter);

impl<'a> StackFormatter<'a> {
    pub fn new(interpreter: &'a Interpreter) -> Self {
        Self(interpreter)
    }
}

impl<'a> fmt::Display for StackFormatter<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> Result<(), fmt::Error> {
        for (i, frame) in self.0.stack_frames.iter().enumerate() {
            writeln!(f, "Frame {i}:")?;
            for variable in &frame.variables {
                if let Some(label) = self.0.interner.resolve(variable.symbol) {
                    writeln!(f, "  {label}: {}", variable.value)?;
                }
            }
        }
        Ok(())
    }
}

impl Interpreter {
    pub fn add_root_frame(&mut self) {
        let symbol = self.interner.get_or_intern_static("<root>");
        self.push_stack_frame(symbol);
    }

    pub fn load_stdlib(&mut self) {
        self.declare_label(
            "print",
            ExprValue::native_func(Rc::new(|args| {
                println!("{args:?}");

                ExprValue::Unit
            })),
        );

        self.declare_label(
            "length",
            ExprValue::native_func(Rc::new(|args| {
                if let Some(ExprValue::Object(obj)) = args.first() {
                    ExprValue::Integer(obj.members.len() as _)
                } else {
                    ExprValue::Unit
                }
            })),
        );

        self.declare_label(
            "has",
            ExprValue::native_func(Rc::new(|args| {
                if let Some(ExprValue::Object(obj)) = args.first()
                    && args.len() >= 2
                {
                    ExprValue::Bool(obj.members.contains_key(&args[1].to_string()))
                } else {
                    ExprValue::Unit
                }
            })),
        );

        self.declare_label(
            "keys",
            ExprValue::native_func(Rc::new(|args| {
                if let Some(ExprValue::Object(obj)) = args.first() {
                    ExprValue::Object(Rc::new(ObjectData {
                        name: "keys".to_string(),
                        members: obj
                            .members
                            .keys()
                            .enumerate()
                            .map(|(i, k)| (i.to_string(), ExprValue::String(k.clone())))
                            .collect(),
                    }))
                } else {
                    ExprValue::Unit
                }
            })),
        );

        self.declare_label(
            "values",
            ExprValue::native_func(Rc::new(|args| {
                if let Some(ExprValue::Object(obj)) = args.first() {
                    ExprValue::Object(Rc::new(ObjectData {
                        name: "values".to_string(),
                        members: obj
                            .members
                            .values()
                            .enumerate()
                            .map(|(i, v)| (i.to_string(), v.clone()))
                            .collect(),
                    }))
                } else {
                    ExprValue::Unit
                }
            })),
        );
    }

    pub fn stack_formatter(&self) -> StackFormatter<'_> {
        StackFormatter::new(self)
    }

    fn exec_func(
        &mut self,
        symbol: Symbol,
        args: Vec<ExprValue>,
        function: &FunctionInner,
    ) -> Result<ExprValue, WalkingError> {
        match function {
            FunctionInner::NativeFunction(NativeFunction(pointer)) => Ok(pointer(args)),
            FunctionInner::InterpFunction {
                args: arg_symbols,
                body,
            } => {
                if arg_symbols.len() != args.len() {
                    return Err(WalkingError::ArgumentCountMismatch(
                        arg_symbols.len(),
                        args.len(),
                    ));
                }

                let res = self.in_stack_frame(symbol, |this| {
                    for (arg, label) in args.into_iter().zip(arg_symbols.iter()) {
                        this.declare(*label, arg);
                    }

                    this.interpret(body.iter())
                });

                self.control_flow_flags.remove(ControlFlowFlags::Return);

                res
            }
        }
    }

    fn push_stack_frame(&mut self, symbol: Symbol) {
        if self.stack_frames.len() > 1000 {
            println!("{:?}", self.stack_frames);
            panic!("Stack overflow!")
        }

        self.stack_frames.push(StackFrame {
            symbol,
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
        if let Some(frame) = self.stack_frames.last_mut() {
            let keep = frame
                .variables
                .iter()
                .rposition(|v| v.scope_depth != self.scope_depth)
                .map_or(0, |i| i + 1);
            frame.variables.truncate(keep);
        }

        self.scope_depth -= 1;
    }

    fn in_stack_frame(
        &mut self,
        symbol: Symbol,
        callback: impl FnOnce(&mut Self) -> Result<ExprValue, WalkingError>,
    ) -> Result<ExprValue, WalkingError> {
        self.push_stack_frame(symbol);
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

    pub fn lookup(&self, symbol: Symbol) -> Option<&ExprValue> {
        self.stack_frames.iter().rev().find_map(|frame| {
            frame
                .variables
                .iter()
                .rev()
                .find(|var| var.symbol == symbol)
                .map(|var| &var.value)
        })
    }

    pub fn lookup_mut(&mut self, symbol: Symbol) -> Option<&mut ExprValue> {
        self.stack_frames.iter_mut().rev().find_map(|frame| {
            frame
                .variables
                .iter_mut()
                .rev()
                .find(|var| var.symbol == symbol)
                .map(|var| &mut var.value)
        })
    }

    pub fn lookup_label(&self, label: impl AsRef<str>) -> Result<&ExprValue, WalkingError> {
        self.interner
            .get(label.as_ref())
            .and_then(|s| self.lookup(s))
            .ok_or_else(|| WalkingError::MissingVariable(label.as_ref().to_string()))
    }

    pub fn lookup_call_label(
        &mut self,
        label: impl AsRef<str>,
        args: Vec<ExprValue>,
    ) -> Result<ExprValue, WalkingError> {
        let symbol = self
            .interner
            .get(label.as_ref())
            .ok_or_else(|| WalkingError::MissingFunction(label.as_ref().to_string()))?;

        self.lookup_call(symbol, args)
    }

    pub fn lookup_call(
        &mut self,
        symbol: Symbol,
        args: Vec<ExprValue>,
    ) -> Result<ExprValue, WalkingError> {
        let value = self.lookup(symbol).ok_or_else(|| {
            self.interner
                .resolve(symbol)
                .map(|s| s.to_string())
                .map(WalkingError::MissingVariable)
                .unwrap_or_else(|| WalkingError::MissingSymbol(symbol))
        })?;

        let func = value.as_function()?.clone();

        self.exec_func(symbol, args, &func)
    }

    pub fn assign(&mut self, symbol: Symbol, value: ExprValue) -> Result<(), WalkingError> {
        self.lookup_mut(symbol).map(|v| *v = value).ok_or_else(|| {
            self.interner
                .resolve(symbol)
                .map(|s| s.to_string())
                .map(WalkingError::MissingVariable)
                .unwrap_or_else(|| WalkingError::MissingSymbol(symbol))
        })
    }

    pub fn assign_label(
        &mut self,
        label: impl AsRef<str>,
        value: ExprValue,
    ) -> Result<(), WalkingError> {
        let symbol = self
            .interner
            .get(label.as_ref())
            .ok_or_else(|| WalkingError::MissingVariable(label.as_ref().to_string()))?;
        self.assign(symbol, value)
    }

    pub fn declare_label(&mut self, label: impl AsRef<str>, value: ExprValue) {
        let symbol = self.intern(label);
        self.declare(symbol, value)
    }

    pub fn declare(&mut self, symbol: Symbol, value: ExprValue) {
        let Some(frame) = self.stack_frames.last_mut() else {
            eprintln!("Warning missing stack frame, failed to declare");
            return;
        };

        frame.variables.push(StackVariable {
            value,
            symbol,
            scope_depth: self.scope_depth,
        });
    }

    fn intern(&mut self, s: impl AsRef<str>) -> Symbol {
        self.interner.get_or_intern(s)
    }

    /// Assign to an LValue (place expression)
    pub fn assign_lvalue(&mut self, lvalue: &LValue, value: ExprValue) -> Result<(), WalkingError> {
        match lvalue {
            LValue::Ident(name) => self.assign_label(name, value),
            LValue::Field { receiver, field } => {
                // Get the object, modify it, and put it back
                let obj = self.eval(receiver)?;
                let obj_data = obj.as_object()?;

                // Create a new object with the updated field
                let mut new_members = obj_data.members.clone();
                new_members.insert(field.clone(), value);

                let new_obj = ExprValue::object(obj_data.name.clone(), new_members);

                // Now we need to assign the new object back to wherever it came from
                match receiver.as_ref() {
                    Expr::Ident(name) => self.assign_label(name, new_obj),
                    Expr::FieldAccess { reciever, accessor } => self.assign_lvalue(
                        &LValue::Field {
                            receiver: reciever.clone(),
                            field: accessor.clone(),
                        },
                        new_obj,
                    ),
                    _ => Err(WalkingError::InvalidDataType(
                        "Cannot assign to this expression".to_string(),
                    )),
                }
            }
            LValue::Index { receiver, index } => {
                // Get the object, modify it, and put it back
                let obj = self.eval(receiver)?;
                let obj_data = obj.as_object()?;

                // Create a new object with the updated field
                let mut new_members = obj_data.members.clone();

                match self.eval(index)? {
                    ExprValue::Integer(x) => new_members.insert(x.to_string(), value),
                    x => return Err(WalkingError::InvalidDataType(x.to_string())),
                };

                let new_obj = ExprValue::object(obj_data.name.clone(), new_members);

                // Now we need to assign the new object back to wherever it came from
                match receiver.as_ref() {
                    Expr::Ident(name) => self.assign_label(name, new_obj),
                    Expr::FieldAccess { reciever, accessor } => self.assign_lvalue(
                        &LValue::Field {
                            receiver: reciever.clone(),
                            field: accessor.clone(),
                        },
                        new_obj,
                    ),
                    _ => Err(WalkingError::InvalidDataType(
                        "Cannot assign to this expression".to_string(),
                    )),
                }
            }
        }
    }

    #[inline]
    fn anonymous_symbol(&mut self) -> Symbol {
        self.interner.get_or_intern_static("<anonymous>")
    }

    /// Bind a pattern to a value, declaring new variables (used in let statements)
    pub fn bind_pattern(
        &mut self,
        pattern: &Pattern,
        value: ExprValue,
    ) -> Result<(), WalkingError> {
        match pattern {
            Pattern::Wildcard => Ok(()), // Discard the value
            Pattern::Ident(name) => {
                self.declare_label(name, value);
                Ok(())
            }
            Pattern::LiteralInt(_) | Pattern::LiteralBool(_) => Err(WalkingError::InvalidDataType(
                "Cannot bind to a literal pattern".to_string(),
            )),
            Pattern::Tuple(_) => Err(WalkingError::InvalidDataType(
                "Tuple destructuring not yet supported".to_string(),
            )),
            Pattern::Struct { .. } => Err(WalkingError::InvalidDataType(
                "Struct destructuring not yet supported".to_string(),
            )),
        }
    }

    /// Assign a pattern to a value, assigning to existing variables (used in assignments)
    pub fn assign_pattern(
        &mut self,
        pattern: &Pattern,
        value: ExprValue,
    ) -> Result<(), WalkingError> {
        match pattern {
            Pattern::Wildcard => Ok(()), // Discard the value
            Pattern::Ident(name) => self.assign_label(name, value),
            Pattern::LiteralInt(_) | Pattern::LiteralBool(_) => Err(WalkingError::InvalidDataType(
                "Cannot assign to a literal pattern".to_string(),
            )),
            Pattern::Tuple(_) => Err(WalkingError::InvalidDataType(
                "Tuple destructuring in assignment not yet supported".to_string(),
            )),
            Pattern::Struct { .. } => Err(WalkingError::InvalidDataType(
                "Struct destructuring in assignment not yet supported".to_string(),
            )),
        }
    }

    fn eval(&mut self, expr: &Expr) -> Result<ExprValue, WalkingError> {
        use BinaryOperator as BO;
        use Expr as E;
        use ExprValue as EV;

        match expr {
            E::Ident(x) => self.lookup_label(x).cloned(),
            E::Integer(x) => Ok(EV::Integer(*x)),
            E::Float(x) => Ok(EV::Float(x.into_inner())),
            E::Bool(x) => Ok(EV::Bool(*x)),
            E::IndexAccess { reciever, expr } => {
                let val = self.eval(expr)?;
                let receiver_val = self.eval(reciever)?;

                if let EV::Object(obj) = receiver_val
                    && let Some(val) = obj.members.get(&val.to_string())
                {
                    return Ok(val.clone());
                }
                Err(WalkingError::MissingField(val.to_string()))
            }
            E::Call(reciever, args) => {
                let mut evaled_args = Vec::with_capacity(args.len());
                for arg in args {
                    evaled_args.push(self.eval(arg)?);
                }

                // If receiver is an identifier, use lookup_call for better stack traces
                if let E::Ident(name) = reciever.as_ref() {
                    return self.lookup_call_label(name, evaled_args);
                }

                // Otherwise evaluate the receiver expression
                let receiver_val = self.eval(reciever)?;
                let func = receiver_val.as_function()?;
                let symbol = self.anonymous_symbol();
                self.exec_func(symbol, evaled_args, func)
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
                let value = cond_val.as_bool()?;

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
                let value = cond_val.as_bool()?;

                if value {
                    self.interpret_in_scope(then_branch)
                } else if let Some(else_branch) = else_branch {
                    self.interpret_in_scope(else_branch)
                } else {
                    Ok(EV::Unit)
                }
            }
            E::StructInit { name, members } => {
                let mut obj = BTreeMap::new();

                for member in members {
                    obj.insert(member.name.clone(), self.eval(&member.expr)?);
                }

                Ok(EV::object(name.to_string(), obj))
            }
            E::FieldAccess { reciever, accessor } => {
                let obj = self.eval(reciever)?;
                let obj_data = obj.as_object()?;

                obj_data
                    .members
                    .get(accessor)
                    .cloned()
                    .ok_or_else(|| WalkingError::MissingField(accessor.clone()))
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
                let obj_data = receiver_val.as_object()?;

                let member = obj_data
                    .members
                    .get(method)
                    .ok_or_else(|| WalkingError::MissingField(method.clone()))?;

                let func = member.as_function()?;

                let symbol = self.intern(method);
                self.exec_func(symbol, evaled_args, func)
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
                    target,
                    rhs,
                    declaration,
                } => {
                    let rhs = self.eval(rhs)?;

                    match target {
                        AssignmentTarget::LValue(lvalue) => {
                            if *declaration {
                                // `let obj.field = 5` doesn't make sense
                                return Err(WalkingError::InvalidDataType(
                                    "Cannot use 'let' with field/index assignment".to_string(),
                                ));
                            }
                            self.assign_lvalue(lvalue, rhs)?;
                        }
                        AssignmentTarget::Pattern(pattern) => {
                            if *declaration {
                                self.bind_pattern(pattern, rhs)?;
                            } else {
                                self.assign_pattern(pattern, rhs)?;
                            }
                        }
                    }
                }
                Stmt::FunctionDefinition {
                    name,
                    args,
                    return_type: _,
                    body,
                } => {
                    // Extract just the argument names (ignore type annotations for now)
                    let arg_symbols: Vec<Symbol> =
                        args.iter().map(|arg| self.intern(&arg.name)).collect();
                    self.declare_label(name, ExprValue::function(arg_symbols, body.clone()));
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
