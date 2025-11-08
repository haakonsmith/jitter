use std::io::{self, Cursor};

use dynasmrt::{Assembler, ExecutableBuffer, aarch64::Aarch64Relocation, dynasm};
use dynasmrt::{DynasmApi, DynasmLabelApi};
use parser::{Expr, ParserExt as _};

#[derive(Debug, thiserror::Error)]
pub enum JitError {
    #[error("Failed assembly")]
    Assembly(Assembler<Aarch64Relocation>),

    #[error("Io error {0}")]
    Io(#[from] io::Error),

    #[error("parsing error {0}")]
    Parsing(#[from] parser::ParsingError),

    #[error("invalid root node {0:?}")]
    InvalidRootNode(Expr),

    #[error("node {0:?}")]
    Node(Expr),
}

pub fn assemble(ops: &mut Assembler<Aarch64Relocation>, node: Expr) -> Result<(), JitError> {
    match node {
        parser::Expr::Binary { a, b, operator } => {
            let a = match *a {
                Expr::IntegerLiteral(lit) => lit,
                Expr::Binary { a, b, operator } => todo!(),
            };
            let b = match *b {
                Expr::IntegerLiteral(lit) => lit,
                Expr::Binary { a, b, operator } => todo!(),
            };

            match operator {
                parser::BinaryOperator::Plus => {
                    dynasm!(ops
                        ; .arch aarch64
                        ; mov x0, (a) as u64
                        ; mov x1, (b) as u64
                        ; add x0, x1, x0
                    );
                }
            }
        }
        node => return Err(JitError::Node(node)),
    };

    Ok(())
}

pub fn jit(string: &str) -> Result<ExecutableBuffer, JitError> {
    let mut read = Cursor::new(string);

    let ast = read.parser();

    let mut ops = dynasmrt::aarch64::Assembler::new()?;
    // let string = "Hello World!";

    dynasm!(ops
        ; .arch aarch64
        ; ->hello:
    );

    for node in ast {
        let node = node?;

        assemble(&mut ops, node)?;

        // match node {
        //     parser::Node::Binary { a, b, operator } => {}
        //     node => return Err(JitError::InvalidRootNode(node)),
        // }
    }

    dynasm!(ops
        ; ret
    );

    ops.finalize().map_err(JitError::Assembly)
}

// pub fn interp_node(node: Node) -> Result<(), JitError> {
//     match node {
//         parser::Node::Binary { a, b, operator } => {
//             let a = match *a {
//                 Node::IntegerLiteral(lit) => lit,
//                 Node::Binary { a, b, operator } => todo!(),
//             };
//             let b = match *b {
//                 Node::IntegerLiteral(lit) => lit,
//                 Node::Binary { a, b, operator } => todo!(),
//             };

//             match operator
//         }
//         node => return Err(JitError::Node(node)),
//     }
// }

// pub fn interpret(string: &str) -> Result<(), JitError> {
//     let mut read = Cursor::new(string);

//     let ast = read.parser();
// }
