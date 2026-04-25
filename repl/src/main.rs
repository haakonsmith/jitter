use std::io::{Read, Write as _};

use ariadne::{Color, Label, Report, ReportKind, Source};
use clap::Parser;
use clap_stdin::FileOrStdin;
use eyre::bail;
use interpreter::{ExprValue, Interpreter, RuntimeError};
use parser::{Rich, lexer::Token};
use rustyline::error::ReadlineError;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    #[clap(default_value = "-")]
    input: Vec<FileOrStdin>,
}

fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;
    let args = Args::parse();

    let mut interpreter = create_interpreter();

    for input in args.input {
        if input.is_stdin() {
            run_interactive(&mut interpreter)?;
        } else {
            let name = input.filename().to_string();
            run_file(&mut interpreter, &name, input.into_reader()?)?;

            eprintln!("Loaded {name}");
        }
    }

    Ok(())
}

fn run_file(
    interpreter: &mut Interpreter,
    name: &str,
    mut input: impl Read,
) -> color_eyre::Result<()> {
    let mut buf = Vec::new();
    input.read_to_end(&mut buf)?;
    let source = String::from_utf8(buf)?;

    let stmts = parse_stmts(name, &source)?;

    match interpreter.interpret(&stmts) {
        Ok(ExprValue::Unit) => {}
        Ok(val) => println!("{val:?}"),
        Err(err) => print_runtime_error(name, &source, &err)?,
    }

    Ok(())
}

fn run_interactive(interpreter: &mut Interpreter) -> color_eyre::Result<()> {
    println!("Welcome to JITTER repl");

    let mut rl = rustyline::DefaultEditor::new()?;

    print_prompt()?;

    loop {
        let line = match rl.readline(">> ") {
            Ok(line) => line,
            Err(ReadlineError::Interrupted) => {
                println!("Goodbye!");
                break;
            }
            Err(ReadlineError::Eof) => {
                println!("Goodbye!");
                break;
            }
            Err(e) => {
                println!("{e}");
                continue;
            }
        };

        if let Some(cmd) = line.strip_prefix(":") {
            match cmd {
                "quit" | "exit" => break,
                "symbols" | "s" => {
                    println!("{:?}", interpreter.symbol_table);
                    continue;
                }
                "list" | "l" => {
                    println!("{}", interpreter.stack_formatter());
                    continue;
                }
                // "r" | "reload" => break,
                _ => println!("Unknown command: {cmd}"),
            }
        }

        rl.add_history_entry(line.as_str())?;

        if handle_repl_command(&line, interpreter) {
            print_prompt()?;
            continue;
        }

        match parse_stmts(REPL_NAME, &line) {
            Ok(stmts) => match interpreter.interpret(&stmts) {
                Ok(ExprValue::Unit) => {}
                Ok(val) => println!("{val}"),
                Err(e) => print_runtime_error(REPL_NAME, &line, &e)?,
            },
            Err(e) => println!("{e}"),
        }

        print_prompt()?;
    }

    Ok(())
}

fn create_interpreter() -> Interpreter {
    let mut interpreter = Interpreter::default();

    interpreter.add_root_frame();
    interpreter.load_stdlib();

    interpreter
}

fn print_prompt() -> eyre::Result<()> {
    print!("> ");
    std::io::stdout().flush()?;
    Ok(())
}

fn handle_repl_command(line: &str, interpreter: &Interpreter) -> bool {
    match line {
        "@stack" => {
            println!("{:#?}", interpreter.stack_frames);
            true
        }
        _ => false,
    }
}

/// Source name shown by ariadne for code typed at the interactive prompt.
const REPL_NAME: &str = "<repl>";

fn parse_stmts(name: &str, source: &str) -> color_eyre::Result<Vec<ast::Spanned<ast::Stmt>>> {
    let tokens = parser::tokenise(source);

    let (stmts, errors) = parser::parse(tokens).into_output_errors();

    match (stmts, &errors[..]) {
        (Some(stmts), []) => Ok(stmts),
        (_, errs) => {
            for e in errs {
                print_parse_error(name, source, e)?;
            }
            bail!("Parse error");
        }
    }
}

fn print_runtime_error(name: &str, source: &str, e: &RuntimeError) -> color_eyre::Result<()> {
    // If the error has a span attached, render it like a parse error so the offending
    // expression is highlighted in source. Otherwise fall back to a plain message.
    if let Some(span) = e.span.clone() {
        Report::build(ReportKind::Error, (name, span.clone()))
            .with_message("Runtime error")
            .with_label(
                Label::new((name, span))
                    .with_message(e.kind.to_string())
                    .with_color(Color::Red),
            )
            .finish()
            .eprint((name, Source::from(source)))?;
    } else {
        eprintln!("Runtime error: {}", e.kind);
    }
    Ok(())
}

fn print_parse_error(name: &str, source: &str, e: &Rich<Token>) -> color_eyre::Result<()> {
    Report::build(ReportKind::Error, (name, e.span().into_range()))
        .with_message("Failed to parse")
        .with_label(
            Label::new((name, e.span().into_range()))
                .with_message(e.reason().to_string())
                .with_color(Color::Red),
        )
        .with_labels(e.contexts().map(|(label, span)| {
            Label::new((name, span.into_range()))
                .with_message(format!("while parsing this {label}"))
                .with_color(Color::Yellow)
        }))
        .finish()
        .eprint((name, Source::from(source)))?;

    Ok(())
}
