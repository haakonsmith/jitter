use criterion::{Criterion, criterion_group, criterion_main};
use interpreter::Interpreter;
use parser::{parse, tokenise};
use std::hint::black_box;

const FIBONACCI_INPUT: &str = "fn fib(n) {
     if n == 0 { return 0; }
     if n == 1 { return 1; }
     fib(n - 1) + fib(n - 2)
 }
 fib(5)";

fn create_interpreter() -> Interpreter {
    let mut interpreter = Interpreter::default();

    interpreter.push_stack_frame("root".into());

    interpreter
}

fn criterion_benchmark(c: &mut Criterion) {
    let tokens = tokenise(FIBONACCI_INPUT).unwrap();
    let ast = parse(tokens).unwrap();

    c.bench_function("fibonnaci", |b| {
        b.iter_batched(
            || (create_interpreter(), ast.iter()),
            |(mut interpreter, ast)| interpreter.interpret(black_box(ast)),
            criterion::BatchSize::SmallInput,
        )
    });
}

criterion_group!(benches, criterion_benchmark);
criterion_main!(benches);
