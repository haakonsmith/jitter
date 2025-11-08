#![allow(clippy::missing_safety_doc, clippy::fn_to_numeric_cast)]
use dynasmrt::{AssemblyOffset, DynasmApi, DynasmLabelApi, dynasm};

use std::io::Write;
use std::{io, mem, slice};

mod compiler;

fn main() {
    let buf = compiler::jit("1 + 30").unwrap();

    let add_fn: extern "C" fn() -> u64 = unsafe { mem::transmute(buf.ptr(AssemblyOffset(0))) };

    println!("{}", add_fn());

    // let mut ops = dynasmrt::aarch64::Assembler::new().unwrap();
    // let string = "Hello World!";

    // dynasm!(ops
    //     ; .arch aarch64
    //     ; ->hello:
    //     ; .bytes string.as_bytes()
    //     ; .align 8
    //     ; ->print:
    //     ; .u64 print as _
    // );

    // let hello = ops.offset();

    // dynasm!(ops
    //     ; .arch aarch64
    //     ; adr x0, ->hello
    //     ; movz x1, string.len() as u32
    //     ; ldr x9, ->print
    //     ; str x30, [sp, #-16]!
    //     ; blr x9
    //     ; ldr x30, [sp], #16
    //     ; ret
    // );

    // let buf = ops.finalize().unwrap();

    // let hello_fn: extern "C" fn() -> bool = unsafe { mem::transmute(buf.ptr(hello)) };

    // assert!(hello_fn());
}

pub unsafe extern "C" fn print(buffer: *const u8, length: u64) -> bool {
    io::stdout()
        .write_all(unsafe { slice::from_raw_parts(buffer, length as usize) })
        .is_ok()
}
