use std::{
    io::{BufRead, BufReader, Write as _, stdout},
    rc::Rc,
};

use ariadne::{Color, Label, Report, ReportKind, Source};
use clap::Parser;
use clap_stdin::FileOrStdin;
use interpreter::{ExprValue, Interpreter};

/// Simple program to greet a person
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    input: FileOrStdin,
}

pub fn main() -> color_eyre::Result<()> {
    let args = Args::parse();

    let is_stdin = args.input.is_stdin();
    if is_stdin {
        println!("Welcome to JITTER repl");
    }

    let prompt = || -> eyre::Result<()> {
        if !is_stdin {
            return Ok(());
        }

        print!("> ");
        stdout().flush()?;

        Ok(())
    };

    prompt()?;

    let reader = BufReader::new(args.input.into_reader()?).lines();
    let mut interpreter = Interpreter::default();

    interpreter.push_stack_frame("Root".into());
    interpreter.declare(
        "print".to_owned(),
        ExprValue::native_func(Rc::new(|args| {
            println!("{args:?}");

            ExprValue::Unit
        })),
    );

    let mut history = vec![];

    for line in reader {
        let line = line?;

        history.push(line.clone());

        if line == "@stack" {
            let frames = interpreter.stack_frames.clone();
            println!("{:#?}", frames);
            prompt()?;
            continue;
        }

        let tokens = match parser::tokenise(&line) {
            Ok(tokens) => tokens,
            Err(e) => {
                Report::build(ReportKind::Error, ("repl", e.span.clone()))
                    .with_code(3)
                    .with_label(
                        Label::new(("repl", e.span.clone()))
                            .with_message(format!("found unexpected token"))
                            .with_color(Color::Red),
                    )
                    .with_message(format!("{e}"))
                    .finish()
                    .eprint(("repl", Source::from(line.clone())))?;

                prompt()?;
                continue;
            }
        };

        let (stmts, errors) = parser::parse(tokens).into_output_errors();

        let stmts = match (stmts, &errors[..]) {
            (Some(stmts), []) => stmts,
            (_, errs) => {
                for e in errs {
                    Report::build(ReportKind::Error, ("repl", e.span().into_range()))
                        .with_label(
                            Label::new(("repl", e.span().into_range()))
                                .with_message(e.reason().to_string())
                                .with_color(Color::Red),
                        )
                        .with_labels(e.contexts().map(|(label, span)| {
                            Label::new(("repl", span.into_range()))
                                .with_message(format!("while parsing this {label}"))
                                .with_color(Color::Yellow)
                        }))
                        .with_message(format!("Failed to parse"))
                        .finish()
                        .eprint(("repl", Source::from(line.clone())))?;
                }

                prompt()?;
                continue;
            }
        };

        match interpreter.interpret(stmts) {
            Err(e) => {
                println!("{e}");
            }
            Ok(val) => {
                if !matches!(val, ExprValue::Unit) {
                    println!("{val}");
                }
            }
        };

        prompt()?;
    }

    Ok(())
}
