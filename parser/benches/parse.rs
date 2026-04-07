use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use parser::{parse, tokenise};
use std::hint::black_box;

const SIMPLE: &str = "1 + 2 * 3";

const ARITHMETIC: &str = "let x = (1 + 2) * 4 / 3;
let y = 2 + 3 * 5;
let z = x + y;";

const FUNCTIONS: &str = "fn add(x: i32, y: i32) -> i32 { x + y }
fn fib(n) {
    if n == 0 { return 0; }
    if n == 1 { return 1; }
    fib(n - 1) + fib(n - 2)
}
fib(10)";

const COMPLEX: &str = "struct Point { x: i32, y: i32 }

fn distance_squared(p1, p2) {
    let dx = p2.x - p1.x;
    let dy = p2.y - p1.y;
    dx * dx + dy * dy
}

fn main() {
    let result1 = 5 + 3;
    let result2 = 10 * 2;
    let p1 = Point { x: 0, y: 0 };
    let p2 = Point { x: 3, y: 4 };
    let dist = distance_squared(p1, p2);

    let x = 1;
    while x < 100 {
        x += 1;
    }

    loop {
        if x > 200 {
            break x;
        }
        x += 1;
    }
}

main()";

fn bench_tokenise(c: &mut Criterion) {
    let mut group = c.benchmark_group("tokenise");
    group.bench_function("simple", |b| {
        b.iter(|| tokenise(black_box(SIMPLE)).unwrap())
    });
    group.bench_function("arithmetic", |b| {
        b.iter(|| tokenise(black_box(ARITHMETIC)).unwrap())
    });
    group.bench_function("functions", |b| {
        b.iter(|| tokenise(black_box(FUNCTIONS)).unwrap())
    });
    group.bench_function("complex", |b| {
        b.iter(|| tokenise(black_box(COMPLEX)).unwrap())
    });
    group.finish();
}

fn bench_parse(c: &mut Criterion) {
    let mut group = c.benchmark_group("parse");

    group.bench_function("simple", |b| {
        b.iter_batched(|| tokenise(SIMPLE).unwrap(), parse, BatchSize::SmallInput)
    });
    group.bench_function("arithmetic", |b| {
        b.iter_batched(
            || tokenise(ARITHMETIC).unwrap(),
            parse,
            BatchSize::SmallInput,
        )
    });
    group.bench_function("functions", |b| {
        b.iter_batched(
            || tokenise(FUNCTIONS).unwrap(),
            parse,
            BatchSize::SmallInput,
        )
    });
    group.bench_function("complex", |b| {
        b.iter_batched(|| tokenise(COMPLEX).unwrap(), parse, BatchSize::SmallInput)
    });
    group.finish();
}

criterion_group!(benches, bench_tokenise, bench_parse);
criterion_main!(benches);
