use criterion::{BatchSize, Criterion, Throughput, criterion_group, criterion_main};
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

    for (name, input) in [
        ("simple", SIMPLE),
        ("arithmetic", ARITHMETIC),
        ("functions", FUNCTIONS),
        ("complex", COMPLEX),
    ] {
        group.throughput(Throughput::Bytes(input.len() as u64));
        group.bench_function(name, |b| b.iter(|| tokenise(black_box(input)).unwrap()));
    }

    group.finish();
}

fn bench_parse(c: &mut Criterion) {
    let mut group = c.benchmark_group("parse");

    for (name, input) in [
        ("simple", SIMPLE),
        ("arithmetic", ARITHMETIC),
        ("functions", FUNCTIONS),
        ("complex", COMPLEX),
    ] {
        group.throughput(Throughput::Bytes(input.len() as u64));
        group.bench_function(name, |b| {
            b.iter_batched(|| tokenise(input).unwrap(), parse, BatchSize::SmallInput)
        });
    }

    group.finish();
}

criterion_group!(benches, bench_tokenise, bench_parse);
criterion_main!(benches);
