use std::rc::Rc;

use interpreter::{ExprValue, Interpreter};
use parser::{parse, tokenise};

macro_rules! eval {
    ($interp:expr, $input:expr) => {{
        let tokens = tokenise($input);
        let stmts = parse(tokens).unwrap();

        let mut interpreter = $interp;
        interpreter.add_root_frame();

        let res = interpreter.interpret(&stmts);

        println!("{interpreter:#?}");
        println!("{res:?}");

        (interpreter, res)
    }};
    ($input:expr) => {{ eval!(Interpreter::default(), $input) }};
}

#[test]
fn arithmetic() {
    let (_, res) = eval!(
        "let x = (1 + 2) * 4 / 3;
         let y = 2 + 3 * 5;
         let z = x + y;"
    );
    insta::assert_ron_snapshot!(res);
}

#[test]
fn block_scoping() {
    let (_, res) = eval!("let y = { let x = 1; x += 1; x };");
    insta::assert_ron_snapshot!("block_assign", res);

    let (_, res) = eval!("x = { let x = 1; x += 1; x };");
    insta::assert_ron_snapshot!("block_assign_undefined", res);

    let (_, res) = eval!("let x = { let x = 1; x += 1; x }; x");
    insta::assert_ron_snapshot!("block_assign_read", res);
}

#[test]
fn loops() {
    let (_, res) = eval!(
        "let x = 1;
         loop {
             x += 1;
             break x;
         }"
    );
    insta::assert_ron_snapshot!("loop_break", res);

    let (_, res) = eval!(
        "let x = 1;
         while x < 10 {
             x += 1;
         }
         x"
    );
    insta::assert_ron_snapshot!("while_loop", res);

    let (_, res) = eval!(
        "let x = 1;
         loop {
             x += 1;
             if x > 10 {
                 break x;
             }
         }"
    );
    insta::assert_ron_snapshot!("loop_conditional_break", res);
}

#[test]
fn comparisons() {
    let (_, res) = eval!("1 < 2");
    insta::assert_ron_snapshot!("lt_true", res);

    let (_, res) = eval!("1 == 2");
    insta::assert_ron_snapshot!("eq_false", res);
}

#[test]
fn scope_isolation() {
    let (_, res) = eval!(
        "let x = 1;
         loop {
             let y = 1;
             x += 1;
             if x > 10 {
                 break x;
             }
         }
         y"
    );
    insta::assert_ron_snapshot!("loop_scope_leak", res);

    let (_, res) = eval!(
        "let x = 1;
         if x == 1 {
             let y = 1;
         }
         y"
    );
    insta::assert_ron_snapshot!("if_scope_leak", res);
}

#[test]
fn native_functions() {
    let mut interpreter = Interpreter::default();
    interpreter.add_root_frame();
    interpreter.declare(
        "print",
        ExprValue::native_func(Rc::new(|args| {
            println!("{args:?}");
            ExprValue::Unit
        })),
    );

    let (_, res) = eval!(interpreter, "print(1);print(1);print(1);");
    insta::assert_ron_snapshot!(res);
}

#[test]
fn function_calls() {
    let (_, res) = eval!(
        "let y = 5;
         fn f(y) { y }
         f(y + 2)"
    );
    insta::assert_ron_snapshot!("simple_call", res);

    let (_, res) = eval!(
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
    );
    insta::assert_ron_snapshot!("recursive_call", res);

    let (_, res) = eval!(
        "let y = 5;
         fn f(y) {
             loop { return 1; }
         }
         f(y + 2)"
    );
    insta::assert_ron_snapshot!("return_from_loop", res);
}

#[test]
fn typed_functions() {
    let (_, res) = eval!(
        "fn add(x: i32, y: i32) -> i32 {
             x + y
         }
         add(5, 3)"
    );
    insta::assert_ron_snapshot!("typed_args", res);

    let (_, res) = eval!(
        "fn process(x, y: i32, z) {
             x + y + z
         }
         process(1, 2, 3)"
    );
    insta::assert_ron_snapshot!("mixed_typed", res);

    let (_, res) = eval!(
        "fn get_number() -> i32 {
             42
         }
         get_number()"
    );
    insta::assert_ron_snapshot!("return_type_only", res);
}

#[test]
fn structs() {
    let (_, res) = eval!("struct MyStruct { x: u32 } MyStruct { x: 1 }");
    insta::assert_ron_snapshot!("struct_init", res);

    let (_, res) = eval!("struct MyStruct { x: u32 } MyStruct { x: 1 }.x");
    insta::assert_ron_snapshot!("struct_field_access", res);
}

#[test]
fn fib() {
    let (_, res) = eval!(
        "fn fib(n) {
             if n == 0 { return 0; }
             if n == 1 { return 1; }
             fib(n - 1) + fib(n - 2)
         }
         fib(5)"
    );
    insta::assert_ron_snapshot!(res);
}

#[test]
fn main_fn_scoping() {
    let tokens = tokenise(
        "fn main() {
             let y = 1;
             fn f() {
                 let y = 2;
             }
             f();
             y
         }",
    );
    let stmts = parse(tokens).unwrap();
    let mut interpreter = Interpreter::default();
    interpreter.add_root_frame();

    let res = interpreter.interpret(&stmts);
    insta::assert_ron_snapshot!("main_define", res);

    let res = interpreter.lookup_call("main", vec![]);
    insta::assert_ron_snapshot!("main_call", res);
}

#[test]
fn match_variant_with_binding() {
    let (_, res) = eval!(
        "let v = Some { item: 42 };
         v.match {
            Some { item: x } => x + 1,
            None {} => 0,
         }"
    );
    insta::assert_ron_snapshot!(res);
}

#[test]
fn match_literal_and_wildcard() {
    let (_, res) = eval!(
        "let n = 7;
         n.match {
            0 => 100,
            7 => 200,
            _ => 300,
         }"
    );
    insta::assert_ron_snapshot!(res);
}

#[test]
fn match_field_shorthand() {
    let (_, res) = eval!(
        "let v = Wrap { x: 10 };
         v.match { Wrap { x } => x }"
    );
    insta::assert_ron_snapshot!(res);
}

#[test]
fn match_non_exhaustive_errors() {
    let (_, res) = eval!(
        "let n = 5;
         n.match { 0 => 1 }"
    );
    insta::assert_ron_snapshot!(res);
}

#[test]
fn match_chained_after_method_call() {
    // Regression check: `value.method().match { ... }` chains correctly through postfix.
    let (_, res) = eval!(
        "fn get(self) { Some { item: 99 } }
         let obj = Box { get: get };
         obj.get().match {
            Some { item } => item,
            None {} => 0,
         }"
    );
    insta::assert_ron_snapshot!(res);
}
