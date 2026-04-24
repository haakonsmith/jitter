use std::io::{Read, Write as _};

use ariadne::{Color, Label, Report, ReportKind, Source};
use clap::Parser;
use clap_stdin::FileOrStdin;
use eyre::bail;
use interpreter::{ExprValue, Interpreter};
use parser::{Rich, lexer::Token};
use rustyline::error::ReadlineError;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    #[clap(default_value = "-")]
    input: Vec<FileOrStdin>,
}

fn main() -> color_eyre::Result<()> {
    let args = Args::parse();

    let mut interpreter = create_interpreter();

    for input in args.input {
        if input.is_stdin() {
            run_interactive(&mut interpreter)?;
        } else {
            let name = input.filename().to_string();
            run_file(&mut interpreter, input.into_reader()?)?;

            eprintln!("Loaded {name}");
        }
    }

    Ok(())
}

fn run_file(interpreter: &mut Interpreter, mut input: impl Read) -> color_eyre::Result<()> {
    let mut buf = Vec::new();
    input.read_to_end(&mut buf)?;
    let source = String::from_utf8(buf)?;

    let stmts = parse_stmts(&source)?;

    match interpreter.interpret(&stmts) {
        Ok(ExprValue::Unit) => {}
        Ok(val) => println!("{val:?}"),
        Err(err) => println!("{err:?}"),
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

        match parse_stmts(&line) {
            Ok(stmts) => match interpreter.interpret(&stmts) {
                Ok(ExprValue::Unit) => {}
                Ok(val) => println!("{val}"),
                Err(e) => println!("{e}"),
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

fn parse_stmts(source: &str) -> color_eyre::Result<Vec<ast::Stmt>> {
    let tokens = match parser::tokenise(source) {
        Ok(tokens) => tokens,
        Err(e) => {
            print_lexer_error(source, e)?;
            bail!("Tokenisation error");
        }
    };

    let (stmts, errors) = parser::parse(tokens).into_output_errors();

    match (stmts, &errors[..]) {
        (Some(stmts), []) => Ok(stmts),
        (_, errs) => {
            for e in errs {
                print_parse_error(source, e)?;
            }
            bail!("Parse error");
        }
    }
}

fn print_parse_error(source: &str, e: &Rich<Token>) -> color_eyre::Result<()> {
    Report::build(ReportKind::Error, ("repl", e.span().into_range()))
        .with_message("Failed to parse")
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
        .finish()
        .eprint(("repl", Source::from(source)))?;

    Ok(())
}

fn print_lexer_error(
    source: &str,
    e: parser::lexer::TokenisationError<'_>,
) -> color_eyre::Result<()> {
    Report::build(ReportKind::Error, ("repl", e.span.clone()))
        .with_code(3)
        .with_message(format!("{e}"))
        .with_label(
            Label::new(("repl", e.span.clone()))
                .with_message("found unexpected token")
                .with_color(Color::Red),
        )
        .finish()
        .eprint(("repl", Source::from(source)))?;

    Ok(())
}
