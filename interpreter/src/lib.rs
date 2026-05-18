use std::{
    cell::RefCell,
    collections::HashMap,
    fmt,
    hash::{Hash, Hasher},
    rc::Rc,
};

use ast::{
    BinaryOperator, Expr, Lit, MemberDefinition, Pattern, Place, Span, Spanned, Stmt, SumMember,
    UnaryOperator,
};
use enumset::EnumSet;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use string_interner::{DefaultBackend, StringInterner, symbol::SymbolU32};

pub type Symbol = SymbolU32;
pub type Interner = StringInterner<DefaultBackend>;

/// Anything that can be resolved to a Symbol — either a Symbol directly or a string to intern.
pub trait IntoSymbol {
    fn into_symbol(self, interner: &mut Interner) -> Symbol;
}

impl IntoSymbol for Symbol {
    fn into_symbol(self, _interner: &mut Interner) -> Symbol {
        self
    }
}

impl IntoSymbol for &str {
    fn into_symbol(self, interner: &mut Interner) -> Symbol {
        interner.get_or_intern(self)
    }
}

impl IntoSymbol for &String {
    fn into_symbol(self, interner: &mut Interner) -> Symbol {
        interner.get_or_intern(self.as_str())
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Clone)]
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

/// Runtime error with optional source-span attached. Helpers (`as_bool`, `lookup`, etc.)
/// still return bare `WalkingError`; these get auto-promoted via `From<WalkingError>` when
/// they bubble through `?` into a `Result<_, RuntimeError>`. The walker attaches the span
/// of the current `Spanned<Expr>` / `Spanned<Stmt>` at each boundary, so the deepest source
/// of the failure ends up with the most specific span.
#[derive(Debug, thiserror::Error, PartialEq, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[error("{kind}")]
pub struct RuntimeError {
    pub kind: WalkingError,
    pub span: Option<Span>,
}

impl RuntimeError {
    pub fn new(kind: WalkingError) -> Self {
        Self { kind, span: None }
    }

    /// Attach a span only if none was previously set, so the innermost failure wins.
    pub fn with_span(mut self, span: Span) -> Self {
        if self.span.is_none() {
            self.span = Some(span);
        }
        self
    }
}

impl From<WalkingError> for RuntimeError {
    fn from(kind: WalkingError) -> Self {
        Self::new(kind)
    }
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
        body: Vec<Spanned<Stmt>>,
    },
}

/// Shared, mutable object state. Stored as `Rc<RefCell<ObjectData>>` inside `ExprValue::Object`
/// so that bindings, function arguments, and captured fields all see writes performed through any
/// alias — this is what gives the language reference semantics for objects (Python/JS/Lua-style).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ObjectData {
    pub name: String,
    pub members: HashMap<ExprValue, ExprValue>,
}

impl ObjectData {
    pub fn get(&self, key: &ExprValue) -> Result<&ExprValue, WalkingError> {
        self.members
            .get(key)
            .ok_or(WalkingError::MissingField(key.to_string()))
    }
}

pub type ObjectRef = Rc<RefCell<ObjectData>>;

#[derive(Debug, Default, Clone, derive_more::From)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ExprValue {
    #[default]
    Unit,
    Float(f64),
    Integer(isize),
    String(String),
    Bool(bool),
    Function(Rc<FunctionInner>),
    Object(ObjectRef),
}

// Pointer identity for Object/Function (and content equality for primitives) keeps the
// Hash/PartialEq pair consistent — required for using ExprValue as a HashMap key. Two object
// references are equal iff they point to the same allocation; cloning an `ExprValue::Object`
// just bumps the refcount and yields an equal value.
impl PartialEq for ExprValue {
    fn eq(&self, other: &Self) -> bool {
        use ExprValue::*;
        match (self, other) {
            (Unit, Unit) => true,
            (Float(a), Float(b)) => a == b,
            (Integer(a), Integer(b)) => a == b,
            (String(a), String(b)) => a == b,
            (Bool(a), Bool(b)) => a == b,
            (Function(a), Function(b)) => Rc::ptr_eq(a, b),
            (Object(a), Object(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Eq for ExprValue {}

impl Hash for ExprValue {
    fn hash<H: Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            ExprValue::Unit => {}
            ExprValue::Float(f) => f.to_bits().hash(state),
            ExprValue::Integer(i) => i.hash(state),
            ExprValue::String(s) => s.hash(state),
            ExprValue::Bool(b) => b.hash(state),
            ExprValue::Function(f) => Rc::as_ptr(f).hash(state),
            ExprValue::Object(o) => Rc::as_ptr(o).hash(state),
        }
    }
}

impl ExprValue {
    pub fn native_func(func: Rc<dyn Fn(Vec<ExprValue>) -> ExprValue>) -> ExprValue {
        ExprValue::Function(Rc::new(FunctionInner::NativeFunction(NativeFunction(func))))
    }

    pub fn function(args: Vec<Symbol>, body: Vec<Spanned<Stmt>>) -> ExprValue {
        ExprValue::Function(Rc::new(FunctionInner::InterpFunction { args, body }))
    }

    pub fn object(name: String, members: HashMap<ExprValue, ExprValue>) -> ExprValue {
        ExprValue::Object(Rc::new(RefCell::new(ObjectData { name, members })))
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

    /// Extract an object handle or return an error.
    pub fn as_object(&self) -> Result<&ObjectRef, WalkingError> {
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
                let obj = obj.borrow();
                if obj.members.is_empty() {
                    return write!(f, "{} {{}}", obj.name);
                }
                write!(f, "{} {{ ", obj.name)?;
                let mut members = obj.members.iter().peekable();
                while let Some((key, value)) = members.next() {
                    // Render string keys as bare identifiers (matches source syntax),
                    // anything else falls back to Display in brackets to disambiguate.
                    match key {
                        ExprValue::String(s) => write!(f, "{s}: {value}")?,
                        other => write!(f, "[{other}]: {value}")?,
                    }
                    if members.peek().is_some() {
                        write!(f, ", ")?;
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

#[derive(Debug, Clone)]
pub enum StaticSymbol {
    Struct(Vec<MemberDefinition>),
    Sum(Vec<SumMember>),
}

#[derive(Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Interpreter {
    #[serde(skip)]
    interner: StringInterner<DefaultBackend>,
    pub stack_frames: Vec<StackFrame>,
    #[serde(skip)]
    pub symbol_table: HashMap<Symbol, StaticSymbol>,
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
            symbol_table: _,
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
        self.declare(
            "print",
            ExprValue::native_func(Rc::new(|args| {
                // Space-separated Display formatting, like Python's print.
                let mut iter = args.iter().peekable();
                while let Some(arg) = iter.next() {
                    if iter.peek().is_some() {
                        print!("{arg} ");
                    } else {
                        println!("{arg}");
                    }
                }
                if args.is_empty() {
                    println!();
                }
                ExprValue::Unit
            })),
        );

        self.declare(
            "length",
            ExprValue::native_func(Rc::new(|args| {
                if let Some(ExprValue::Object(obj)) = args.first() {
                    ExprValue::Integer(obj.borrow().members.len() as _)
                } else {
                    ExprValue::Unit
                }
            })),
        );

        self.declare(
            "has",
            ExprValue::native_func(Rc::new(|args| {
                if let Some(ExprValue::Object(obj)) = args.first()
                    && args.len() >= 2
                {
                    ExprValue::Bool(obj.borrow().members.contains_key(&args[1]))
                } else {
                    ExprValue::Unit
                }
            })),
        );

        self.declare(
            "keys",
            ExprValue::native_func(Rc::new(|args| {
                if let Some(ExprValue::Object(obj)) = args.first() {
                    let members = obj
                        .borrow()
                        .members
                        .keys()
                        .enumerate()
                        .map(|(i, k)| (ExprValue::Integer(i as _), k.clone()))
                        .collect();
                    ExprValue::object("keys".to_string(), members)
                } else {
                    ExprValue::Unit
                }
            })),
        );

        self.declare(
            "values",
            ExprValue::native_func(Rc::new(|args| {
                if let Some(ExprValue::Object(obj)) = args.first() {
                    let members = obj
                        .borrow()
                        .members
                        .values()
                        .enumerate()
                        .map(|(i, v)| (ExprValue::Integer(i as _), v.clone()))
                        .collect();
                    ExprValue::object("values".to_string(), members)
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
        symbol: impl IntoSymbol,
        args: Vec<ExprValue>,
        function: &FunctionInner,
    ) -> Result<ExprValue, RuntimeError> {
        match function {
            FunctionInner::NativeFunction(NativeFunction(pointer)) => Ok(pointer(args)),
            FunctionInner::InterpFunction {
                args: arg_symbols,
                body,
            } => {
                if arg_symbols.len() != args.len() {
                    return Err(
                        WalkingError::ArgumentCountMismatch(arg_symbols.len(), args.len()).into(),
                    );
                }

                let symbol = symbol.into_symbol(&mut self.interner);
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
        callback: impl FnOnce(&mut Self) -> Result<ExprValue, RuntimeError>,
    ) -> Result<ExprValue, RuntimeError> {
        self.push_stack_frame(symbol);
        let res = callback(self);
        self.pop_stack_frame();
        res
    }

    fn in_scope(
        &mut self,
        callback: impl FnOnce(&mut Self) -> Result<ExprValue, RuntimeError>,
    ) -> Result<ExprValue, RuntimeError> {
        self.push_scope();
        let res = callback(self);
        self.pop_scope();
        res
    }

    fn interpret_in_scope<'a>(
        &mut self,
        stmts: impl IntoIterator<Item = &'a Spanned<Stmt>>,
    ) -> Result<ExprValue, RuntimeError> {
        self.in_scope(|this| this.interpret(stmts))
    }

    fn lookup_symbol(&self, symbol: Symbol) -> Option<&ExprValue> {
        self.stack_frames.iter().rev().find_map(|frame| {
            frame
                .variables
                .iter()
                .rev()
                .find(|var| var.symbol == symbol)
                .map(|var| &var.value)
        })
    }

    fn lookup_symbol_mut(&mut self, symbol: Symbol) -> Option<&mut ExprValue> {
        self.stack_frames.iter_mut().rev().find_map(|frame| {
            frame
                .variables
                .iter_mut()
                .rev()
                .find(|var| var.symbol == symbol)
                .map(|var| &mut var.value)
        })
    }

    pub fn lookup(&mut self, key: impl IntoSymbol) -> Result<&ExprValue, WalkingError> {
        let symbol = key.into_symbol(&mut self.interner);
        self.lookup_symbol(symbol).ok_or_else(|| {
            WalkingError::MissingVariable(
                self.interner
                    .resolve(symbol)
                    .unwrap_or("<unknown>")
                    .to_string(),
            )
        })
    }

    pub fn lookup_call(
        &mut self,
        key: impl IntoSymbol,
        args: Vec<ExprValue>,
    ) -> Result<ExprValue, RuntimeError> {
        let symbol = key.into_symbol(&mut self.interner);

        let func = self
            .lookup_symbol(symbol)
            .ok_or_else(|| {
                WalkingError::MissingFunction(
                    self.interner
                        .resolve(symbol)
                        .unwrap_or("<unknown>")
                        .to_string(),
                )
            })?
            .as_function()?
            .clone();

        self.exec_func(symbol, args, &func)
    }

    pub fn assign(&mut self, key: impl IntoSymbol, value: ExprValue) -> Result<(), WalkingError> {
        let symbol = key.into_symbol(&mut self.interner);
        self.lookup_symbol_mut(symbol)
            .map(|v| *v = value)
            .ok_or_else(|| {
                WalkingError::MissingVariable(
                    self.interner
                        .resolve(symbol)
                        .unwrap_or("<unknown>")
                        .to_string(),
                )
            })
    }

    pub fn declare(&mut self, key: impl IntoSymbol, value: ExprValue) {
        let symbol = key.into_symbol(&mut self.interner);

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

    #[inline]
    fn anonymous_symbol(&mut self) -> Symbol {
        self.interner.get_or_intern_static("<anonymous>")
    }

    /// Write a value to a place.
    /// If `declaring` is true, creates new bindings (like `let`).
    /// If `declaring` is false, mutates existing locations.
    ///
    /// Field/Index writes mutate the receiver's `RefCell` in place — every alias of the
    /// underlying `ObjectRef` sees the change, so the iterator pattern in `array.jitter`
    /// (where `next(self)` mutates `self.index`) actually persists across calls.
    pub fn assign_place(
        &mut self,
        place: &Place,
        value: ExprValue,
        declaring: bool,
    ) -> Result<(), RuntimeError> {
        match place {
            Place::Ident(name) => {
                if declaring {
                    self.declare(name, value);
                    Ok(())
                } else {
                    self.assign(name, value).map_err(Into::into)
                }
            }
            Place::Wildcard => Ok(()),
            Place::Field { receiver, field } => {
                if declaring {
                    return Err(WalkingError::InvalidDataType(
                        "Cannot use 'let' with field assignment".to_string(),
                    )
                    .into());
                }
                let obj = self.eval(receiver.as_ref())?;
                obj.as_object()?
                    .borrow_mut()
                    .members
                    .insert(ExprValue::String(field.clone()), value);
                Ok(())
            }
            Place::Index { receiver, index } => {
                if declaring {
                    return Err(WalkingError::InvalidDataType(
                        "Cannot use 'let' with index assignment".to_string(),
                    )
                    .into());
                }
                let obj = self.eval(receiver.as_ref())?;
                let key = self.eval(index.as_ref())?;
                obj.as_object()?.borrow_mut().members.insert(key, value);
                Ok(())
            }
            Place::Tuple(_) => Err(WalkingError::InvalidDataType(
                "Tuple destructuring not yet supported".to_string(),
            )
            .into()),
            Place::Struct { .. } => Err(WalkingError::InvalidDataType(
                "Struct destructuring not yet supported".to_string(),
            )
            .into()),
        }
    }

    /// Try to match `pat` against `value`. Returns `Some(bindings)` on success — the bindings
    /// are the names introduced by `Bind` patterns (and shorthand variant fields), to be
    /// declared in a fresh scope by the caller. `None` means this arm doesn't match; the caller
    /// should try the next one.
    fn try_match(
        &self,
        pat: &Pattern,
        value: &ExprValue,
    ) -> Option<Vec<(String, ExprValue)>> {
        match pat {
            Pattern::Wildcard => Some(vec![]),
            Pattern::Bind(name) => Some(vec![(name.clone(), value.clone())]),
            Pattern::Literal(lit) => {
                let lit_val = match lit {
                    Lit::Integer(n) => ExprValue::Integer(*n),
                    Lit::Float(f) => ExprValue::Float(f.into_inner()),
                    Lit::Bool(b) => ExprValue::Bool(*b),
                };
                (lit_val == *value).then(Vec::new)
            }
            Pattern::Variant { name, fields } => {
                let obj = value.as_object().ok()?;
                let obj = obj.borrow();
                if obj.name != *name {
                    return None;
                }
                let mut bindings = vec![];
                for (field_name, sub_pat) in fields {
                    let key = ExprValue::String(field_name.clone());
                    let field_val = obj.members.get(&key)?;
                    bindings.extend(self.try_match(&sub_pat.node, field_val)?);
                }
                Some(bindings)
            }
        }
    }

    fn eval(&mut self, expr: &Spanned<Expr>) -> Result<ExprValue, RuntimeError> {
        // Attach the current expression's span to any error that didn't already carry one,
        // so the deepest source of failure ends up labelled.
        self.eval_inner(expr)
            .map_err(|e| e.with_span(expr.span.clone()))
    }

    fn eval_inner(&mut self, expr: &Spanned<Expr>) -> Result<ExprValue, RuntimeError> {
        use BinaryOperator as BO;
        use Expr as E;
        use ExprValue as EV;

        match &expr.node {
            E::Ident(x) => self.lookup(x).cloned().map_err(Into::into),
            E::Integer(x) => Ok(EV::Integer(*x)),
            E::Float(x) => Ok(EV::Float(x.into_inner())),
            E::Bool(x) => Ok(EV::Bool(*x)),
            E::Error => {
                Err(WalkingError::InvalidDataType("<parse error placeholder>".to_string()).into())
            }
            E::Match { scrutinee, arms } => {
                let value = self.eval(scrutinee.as_ref())?;
                for arm in arms {
                    if let Some(bindings) = self.try_match(&arm.pattern.node, &value) {
                        return self.in_scope(|this| {
                            for (name, v) in bindings {
                                this.declare(&name, v);
                            }
                            this.eval(&arm.body)
                        });
                    }
                }
                Err(
                    WalkingError::InvalidDataType("non-exhaustive match".to_string())
                        .into(),
                )
            }
            E::IndexAccess { reciever, expr } => {
                let val = self.eval(expr.as_ref())?;
                let receiver_val = self.eval(reciever.as_ref())?;

                if let EV::Object(obj) = receiver_val
                    && let Some(val) = obj.borrow().members.get(&val).cloned()
                {
                    return Ok(val);
                }
                Err(WalkingError::MissingField(val.to_string()).into())
            }
            E::Call(reciever, args) => {
                let mut evaled_args = Vec::with_capacity(args.len());
                for arg in args {
                    evaled_args.push(self.eval(arg)?);
                }

                // If receiver is an identifier, use lookup_call for better stack traces
                if let E::Ident(name) = &reciever.node {
                    return self.lookup_call(name, evaled_args);
                }

                // Otherwise evaluate the receiver expression
                let receiver_val = self.eval(reciever.as_ref())?;
                let func = receiver_val.as_function()?;
                let symbol = self.anonymous_symbol();
                self.exec_func(symbol, evaled_args, func)
            }
            E::Unary { a, operator } => {
                let a = self.eval(a.as_ref())?;

                match a {
                    EV::Integer(x) => Ok(EV::Integer(-x)),
                    EV::Bool(x) => Ok(EV::Bool(!x)),
                    _ => Err(WalkingError::UnsupportedUnaryOperatorDataTypes(*operator, a).into()),
                }
            }
            E::Binary { a, b, operator } => {
                let a = self.eval(a.as_ref())?;
                let b = self.eval(b.as_ref())?;

                macro_rules! numeric_ops {
                    ($a:expr, $b:expr, $wrap:path) => {
                        Ok(match operator {
                            BO::Subtract => $wrap($a - $b),
                            BO::Add => $wrap($a + $b),
                            BO::Multiply => $wrap($a * $b),
                            BO::Divide => $wrap($a / $b),
                            BO::LessThan => EV::Bool($a < $b),
                            BO::LessThanOrEqual => EV::Bool($a <= $b),
                            BO::GreaterThan => EV::Bool($a > $b),
                            BO::GreaterThanOrEqual => EV::Bool($a >= $b),
                            BO::Equals => EV::Bool($a == $b),
                            BO::NotEquals => EV::Bool($a != $b),
                        })
                    };
                }

                match (&a, &b) {
                    (EV::Integer(a), EV::Integer(b)) => numeric_ops!(*a, *b, EV::Integer),
                    (EV::Float(a), EV::Float(b)) => numeric_ops!(*a, *b, EV::Float),
                    _ => Err(
                        WalkingError::UnsupportedBinaryOperatorDataTypes(*operator, a, b).into(),
                    ),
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
                let cond_val = self.eval(condition.as_ref())?;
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
                let cond_val = self.eval(condition.as_ref())?;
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
                let mut obj = HashMap::new();

                for member in members {
                    obj.insert(member.name.clone().into(), self.eval(&member.expr)?);
                }

                Ok(EV::object(name.to_string(), obj))
            }
            E::FieldAccess { reciever, accessor } => {
                let obj = self.eval(reciever.as_ref())?;
                let obj_data = obj.as_object()?;
                let key = ExprValue::String(accessor.clone());
                obj_data
                    .borrow()
                    .members
                    .get(&key)
                    .cloned()
                    .ok_or_else(|| WalkingError::MissingField(accessor.clone()).into())
            }
            E::MethodCall {
                reciever,
                method,
                args,
            } => {
                let mut evaled_args = Vec::with_capacity(args.len() + 1);

                let receiver_val = self.eval(reciever.as_ref())?;
                evaled_args.push(receiver_val.clone());

                for arg in args {
                    evaled_args.push(self.eval(arg)?);
                }

                let obj_data = receiver_val.as_object()?;
                // Clone the function out of the borrow so we can release it before exec_func,
                // which may itself reborrow the same object via assign_place.
                let func_value = obj_data
                    .borrow()
                    .members
                    .get(&ExprValue::String(method.clone()))
                    .cloned()
                    .ok_or_else(|| WalkingError::MissingField(method.clone()))?;
                let func = func_value.as_function()?.clone();

                let symbol = self.intern(method);
                self.exec_func(symbol, evaled_args, &func)
            }
            E::For {
                place,
                target,
                body,
            } => {
                let target_val = self.eval(target.as_ref())?;
                let iter_obj = target_val.as_object()?.clone();
                // Pull the `next` function out before the loop so we don't reborrow each turn,
                // and pass the iterator object as `self` so `next(self)` can mutate `self.index`.
                let next_value = iter_obj
                    .borrow()
                    .members
                    .get(&ExprValue::String("next".to_string()))
                    .cloned()
                    .ok_or(WalkingError::MissingField("next".to_string()))?;
                let next_func = next_value.as_function()?.clone();
                loop {
                    let val =
                        self.exec_func("next", vec![ExprValue::Object(iter_obj.clone())], &next_func)?;
                    let val = val.as_object()?.clone();
                    let (variant_name, item) = {
                        let val_borrow = val.borrow();
                        let item = val_borrow
                            .members
                            .get(&ExprValue::String("item".to_string()))
                            .cloned();
                        (val_borrow.name.clone(), item)
                    };
                    if variant_name == "None" {
                        break Ok(ExprValue::Unit);
                    } else if variant_name == "Some" {
                        let item = item.ok_or_else(|| {
                            WalkingError::MissingField("item".to_string())
                        })?;
                        self.assign_place(&place.node, item, true)?;
                        self.interpret(body)?;
                    } else {
                        return Err(WalkingError::InvalidDataType(format!(
                            "{variant_name} is not a valid Option",
                        ))
                        .into());
                    }
                }
            }
        }
    }

    pub fn interpret<'a>(
        &mut self,
        stmts: impl IntoIterator<Item = &'a Spanned<Stmt>>,
    ) -> Result<ExprValue, RuntimeError> {
        let mut last_expr = ExprValue::Unit;
        for stmt in stmts {
            if self.control_flow_flags.contains(ControlFlowFlags::Return) {
                break;
            }

            match &stmt.node {
                Stmt::Error => {
                    return Err(RuntimeError::from(WalkingError::InvalidDataType(
                        "<parse error placeholder>".to_string(),
                    ))
                    .with_span(stmt.span.clone()));
                }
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
                    self.assign_place(&target.node, rhs, *declaration)?;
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
                    self.declare(name, ExprValue::function(arg_symbols, body.clone()));
                }
                Stmt::Return(expr) => {
                    self.control_flow_flags |= ControlFlowFlags::Return;
                    return self.eval(expr);
                }
                Stmt::StructDefinition { name, members } => {
                    let symbol = self.intern(name);
                    self.symbol_table
                        .insert(symbol, StaticSymbol::Struct(members.clone()));
                }
                Stmt::SumDefinition { name, members } => {
                    let symbol = self.intern(name);
                    self.symbol_table
                        .insert(symbol, StaticSymbol::Sum(members.clone()));
                }
            };
        }

        Ok(last_expr)
    }
}
