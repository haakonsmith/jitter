# Jitter

Why the name Jitter? Well I had the half-cocked idea to make a JIT compiler. First I need to make the rest of the compiler so jitter was a name I got stuck with.

This mostly serves as a learning project, if anyone else can learn anything from it, I'll be happy! I'm really looking forward to trying to optimise the parser and compare Chumsky to a handrolled CST.

## Syntax

This mostly borrows from the Rust syntax in every way though I'm sure I'm missing some technically complete aspect.

## State of the project

This is basically a tree-walking, duck-typed copy of Rust that doesn't do a lot right now. It can be used to do Turing complete computation*

```shell
cargo repl                                                                                        
Welcome to JITTER repl
>> let x = 1;
>> x
1
>> x + 2
3
>> fn f(x) { x + x + x + 5 * x }
>> f(3)
24
>> f(x)
8
>>
```

I implemented a janky array system using object string keys (see JS :(). 

```rust
enum Option = None | Some { item: _ };

fn next(self) {
    if self.index > length(self.arr) {
        return None {};
    }

    let pre = self.index;

    self.index += 1;

    if has(self.keys, self.index) {
        Some { item: self.arr[self.keys[self.index]] }
    } else {
        None {}
    }
}

fn iter(arr) {
    let iterator = Iterator {
        keys: keys(arr),
        arr: arr,
        index: 0,
        next: next,
    };

    iterator
}

fn new_array(n) {
    let i = 0;
    let arr = Array {};

    while i < n {
        i += 1;
        arr[i] = 1;
    }

    arr
}

let arr = iter(new_array(4));

print(arr.next()); // Some { item: 1 }
print(arr.next()); // Some { item: 1 }
print(arr.next()); // Some { item: 1 }
print(arr.next()); // None {}
```

You'll notice that some of the syntax is kinda leaning more towards the ML family syntax. This is massively in development, but I'm really happy with how elegant the tree walker is. I'm in the process of creating a CST and moving away from `chumsky`.

*I provide no guarantees that this is Turing complete and have not done the required proofs, but you can loop infinitely, so there's that.

## Building

This project is split across a number of crates but the salient entry point for everyone is probably just:

```
cargo repl
```


## AI Disclosure

Machine translation tools have been used to assist in the development of this project, however, you can ask me about any of the code and I deeply care about code quality.
