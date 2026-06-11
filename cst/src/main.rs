//! Hand-written CST parser scaffold.
//!
//! - A single `SyntaxKind` enum covers both lexer tokens and parser node kinds.
//! - A `Parser` struct emits events as it consumes tokens.
//! - Events are replayed into a cstree GreenNodeBuilder.
//! - Errors are recorded two ways: (a) `SK::Error` nodes in the tree mark the
//!   damaged region; (b) a parallel `Vec<ParseError>` carries typed diagnostics
//!   that the `diagnostic` module lifts into miette reports.
//!
//! Grammar:
//!   Root := Expr?
//!   Expr := Atom (('+'|'-') Atom)*       -- left-assoc, nested in BinExpr
//!   Atom := Number | Ident | '(' Expr ')'

use std::sync::Arc;

use miette::{NamedSource, Report};

use cst::diagnostic::into_diagnostics;
use cst::parser::parse;

fn render(filename: &str, src: &str) {
    let (root, errors) = parse(src);

    println!("=== {filename} ===\n{src}\n");
    println!("--- round-trip ---\n{}\n", root.text());
    println!("--- tree ---\n{root:#?}\n");
    assert_eq!(root.text().to_string(), src, "CST must round-trip");

    if errors.is_empty() {
        println!("(no errors)\n");
        return;
    }

    println!("--- errors ---");
    for e in &errors {
        println!("  {e}");
    }
    println!();

    println!("--- diagnostics ---");
    let named = Arc::new(NamedSource::new(filename, src.to_string()));
    for diag in into_diagnostics(named, errors) {
        eprintln!("{:?}", Report::new(diag));
    }
}

fn main() {
    render("good", "foo + 42 // a comment\n  - (bar - 1)");
    render("bad", "foo + (bar - ) + * 7");
    render("braces", "{}");
    render("unmatched", "(1 + 2 +");
}
