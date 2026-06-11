//! Recursive-descent parser producing a lossless CST + typed parse errors.

use std::fmt;
use std::ops::Range;

use cstree::{Syntax, build::GreenNodeBuilder, syntax::ResolvedNode};

use crate::lexer::{LexToken, SyntaxKind as SK, lex};

// =============================================================================
// Typed parse errors
// =============================================================================

#[derive(Debug, Clone)]
pub struct ParseError {
    pub kind: ParseErrorKind,
    /// Primary span — where the error is reported.
    pub primary: Range<usize>,
}

#[derive(Debug, Clone)]
pub enum ParseErrorKind {
    /// We needed one of `expected` here; we saw `found` instead.
    Expected { expected: ExpectedSet, found: Found },
    /// An opener was matched but the matching closer never arrived.
    UnmatchedDelimiter {
        expected_closer: SK,
        found: Found,
        /// Span of the original opener — used as a secondary label.
        opener: Range<usize>,
    },
    /// Lexer hit a byte it didn't recognise.
    UnknownChar(char),
    /// Tokens left over after the top-level expression was parsed.
    TrailingTokens(Found),
}

/// What the parser was looking for. `Vec` because a grammar decision often
/// has multiple valid continuations (e.g. "expected `+`, `-`, or `)`").
#[derive(Debug, Clone)]
pub struct ExpectedSet(pub Vec<Expected>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expected {
    /// A specific token kind. For tokens with `#[static_text("...")]` we render
    /// the text rather than the variant name.
    Token(SK),
    /// Any of the atom productions (Number | Ident | `(` Expr `)`).
    Atom,
    EndOfInput,
}

#[derive(Debug, Clone)]
pub enum Found {
    Token { kind: SK, text: String },
    Eof,
}

impl ExpectedSet {
    pub fn one(e: Expected) -> Self {
        Self(vec![e])
    }
}

// --- Display impls drive the human-facing messages everywhere ---

impl fmt::Display for Expected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expected::Token(k) => match k.static_text() {
                Some(s) => write!(f, "`{s}`"),
                None => write!(f, "{k:?}"),
            },
            Expected::Atom => f.write_str("atom"),
            Expected::EndOfInput => f.write_str("end of input"),
        }
    }
}

impl fmt::Display for ExpectedSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0.as_slice() {
            [] => f.write_str("<nothing>"),
            [one] => write!(f, "{one}"),
            [a, b] => write!(f, "{a} or {b}"),
            many => {
                let last = many.len() - 1;
                for (i, e) in many.iter().enumerate() {
                    if i == 0 {
                        write!(f, "{e}")?;
                    } else if i == last {
                        write!(f, ", or {e}")?;
                    } else {
                        write!(f, ", {e}")?;
                    }
                }
                Ok(())
            }
        }
    }
}

impl fmt::Display for Found {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Found::Eof => f.write_str("end of input"),
            Found::Token { kind, text } => match kind.static_text() {
                Some(s) => write!(f, "`{s}`"),
                None => write!(f, "`{text}`"),
            },
        }
    }
}

impl fmt::Display for ParseErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseErrorKind::Expected { expected, found } => {
                write!(f, "expected {expected}, found {found}")
            }
            ParseErrorKind::UnmatchedDelimiter {
                expected_closer,
                found,
                ..
            } => {
                let closer = expected_closer.static_text().unwrap_or("?");
                write!(f, "expected `{closer}`, found {found}")
            }
            ParseErrorKind::UnknownChar(c) => write!(f, "unrecognised character `{c}`"),
            ParseErrorKind::TrailingTokens(found) => {
                write!(f, "unexpected {found} after expression")
            }
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}..{}: {}",
            self.primary.start, self.primary.end, self.kind
        )
    }
}

// =============================================================================
// Events emitted by the parser, replayed into the builder.
// =============================================================================

#[derive(Debug, Clone)]
enum Event<'src> {
    Start(SK),
    Finish,
    Token(SK, &'src str),
}

// =============================================================================
// Recursive-descent parser
// =============================================================================

struct Parser<'src> {
    src: &'src str,
    tokens: Vec<LexToken<'src>>,
    pos: usize,
    events: Vec<Event<'src>>,
    errors: Vec<ParseError>,
}

impl<'src> Parser<'src> {
    fn new(src: &'src str) -> Self {
        Self {
            src,
            tokens: lex(src).collect(),
            pos: 0,
            events: Vec::new(),
            errors: Vec::new(),
        }
    }

    fn skip_trivia(&mut self) {
        while let Some((k, t, _)) = self.tokens.get(self.pos) {
            if !matches!(k, SK::Whitespace | SK::Comment) {
                break;
            }
            self.events.push(Event::Token(*k, t));
            self.pos += 1;
        }
    }

    fn current(&mut self) -> Option<SK> {
        self.skip_trivia();
        self.tokens.get(self.pos).map(|(k, ..)| *k)
    }

    /// Span of the current significant token, or a zero-width span at EOF.
    fn current_span(&mut self) -> Range<usize> {
        self.skip_trivia();
        self.tokens
            .get(self.pos)
            .map(|(_, _, sp)| sp.clone())
            .unwrap_or(self.src.len()..self.src.len())
    }

    /// Source text of the current significant token, or `""` at EOF.
    fn current_text(&mut self) -> &'src str {
        self.skip_trivia();
        self.tokens.get(self.pos).map(|(_, t, _)| *t).unwrap_or("")
    }

    /// Snapshot of what we're currently looking at, as a `Found`.
    fn current_found(&mut self) -> Found {
        self.skip_trivia();
        match self.tokens.get(self.pos) {
            Some((k, t, _)) => Found::Token {
                kind: *k,
                text: (*t).to_string(),
            },
            None => Found::Eof,
        }
    }

    fn bump(&mut self) {
        self.skip_trivia();
        let (k, t, _) = self.tokens[self.pos].clone();
        self.events.push(Event::Token(k, t));
        self.pos += 1;
    }

    fn at(&mut self, kind: SK) -> bool {
        self.current() == Some(kind)
    }

    fn eat(&mut self, kind: SK) -> bool {
        if self.at(kind) {
            self.bump();
            true
        } else {
            false
        }
    }

    /// Record a diagnostic at the current position without consuming a token.
    /// Emits a zero-width `Error` node so the tree marks the location.
    fn error(&mut self, kind: ParseErrorKind) {
        let primary = self.current_span();
        self.events.push(Event::Start(SK::Error));
        self.events.push(Event::Finish);
        self.errors.push(ParseError { kind, primary });
    }

    /// Record a diagnostic and consume the offending token inside an `Error`
    /// node. Used when we want to skip past garbage and try to keep parsing.
    fn error_and_bump(&mut self, kind: ParseErrorKind) {
        let primary = self.current_span();
        self.events.push(Event::Start(SK::Error));
        if self.current().is_some() {
            self.bump();
        }
        self.events.push(Event::Finish);
        self.errors.push(ParseError { kind, primary });
    }

    fn start_node(&mut self, kind: SK) {
        self.events.push(Event::Start(kind));
    }

    fn finish_node(&mut self) {
        self.events.push(Event::Finish);
    }

    fn checkpoint(&self) -> usize {
        self.events.len()
    }

    fn start_node_at(&mut self, cp: usize, kind: SK) {
        self.events.insert(cp, Event::Start(kind));
    }
}

// --- grammar productions ---

/// The current token is `Unknown`; consume it as an `UnknownChar` error.
/// Centralised so grammar code never has to inspect raw token text itself.
fn consume_unknown(p: &mut Parser) {
    let c = p.current_text().chars().next().unwrap_or('?');
    p.error_and_bump(ParseErrorKind::UnknownChar(c));
}

fn parse_atom(p: &mut Parser) {
    match p.current() {
        Some(SK::Number) | Some(SK::Ident) => {
            p.start_node(SK::Atom);
            p.bump();
            p.finish_node();
        }
        Some(SK::LParen) => {
            let opener = p.current_span();
            p.start_node(SK::ParenExpr);
            p.bump(); // (
            parse_expr(p);
            if !p.eat(SK::RParen) {
                let found = p.current_found();
                p.error(ParseErrorKind::UnmatchedDelimiter {
                    expected_closer: SK::RParen,
                    found,
                    opener,
                });
            }
            p.finish_node();
        }
        Some(SK::Unknown) => consume_unknown(p),
        Some(_) => {
            let found = p.current_found();
            p.error_and_bump(ParseErrorKind::Expected {
                expected: ExpectedSet::one(Expected::Atom),
                found,
            });
        }
        None => {
            p.error(ParseErrorKind::Expected {
                expected: ExpectedSet::one(Expected::Atom),
                found: Found::Eof,
            });
        }
    }
}

fn parse_expr(p: &mut Parser) {
    let cp = p.checkpoint();
    parse_atom(p);
    while p.at(SK::Plus) || p.at(SK::Minus) {
        p.start_node_at(cp, SK::BinExpr);
        p.bump(); // operator
        parse_atom(p);
        p.finish_node();
    }
}

fn parse_pattern(p: &mut Parser) {
    parse_atom(p);
}

fn parse_let_stmt(p: &mut Parser) {
    p.start_node(SK::LetStmt);
    p.bump();
    parse_pattern(p);
    p.bump();
    parse_expr(p);
    if p.at(SK::Semicolon) {
        p.bump();
    } else {
        let found = p.current_found();
        p.error(ParseErrorKind::Expected {
            expected: ExpectedSet::one(Expected::Token(SK::Semicolon)),
            found,
        });
    }
    p.finish_node();
}

fn parse_stmt(p: &mut Parser) {
    if p.at(SK::LBrace) {
        parse_block(p);
    } else if p.at(SK::Let) {
        parse_let_stmt(p);
    } else {
        let cp = p.checkpoint();
        parse_expr(p);

        if p.at(SK::Equals) {
            p.start_node_at(cp, SK::AssignStmt);
            p.bump();
            parse_expr(p);
            p.finish_node();
        }
    }
}

fn parse_block(p: &mut Parser) {
    p.start_node(SK::Block);
    p.bump();
    while !p.at(SK::RBrace) {
        parse_stmt(p);
    }
    p.bump();
    p.finish_node();
}

fn parse_root(p: &mut Parser) {
    p.start_node(SK::Root);
    if p.current().is_some() {
        parse_stmt(p);
    }
    // Trailing garbage — each significant token gets its own Error node so the
    // CST stays covering. Unknown bytes get the more specific UnknownChar kind.
    while let Some(k) = p.current() {
        if k == SK::Unknown {
            consume_unknown(p);
        } else {
            let found = p.current_found();
            p.error_and_bump(ParseErrorKind::TrailingTokens(found));
        }
    }
    p.skip_trivia(); // trailing trivia after the last significant token
    p.finish_node();
}

// =============================================================================
// Entry point
// =============================================================================

pub fn parse(src: &str) -> (ResolvedNode<SK>, Vec<ParseError>) {
    let mut p = Parser::new(src);
    parse_root(&mut p);
    let errors = p.errors;

    let mut builder: GreenNodeBuilder<'static, 'static, SK> = GreenNodeBuilder::new();
    for ev in p.events {
        match ev {
            Event::Start(k) => builder.start_node(k),
            Event::Finish => builder.finish_node(),
            Event::Token(k, t) => builder.token(k, t),
        }
    }

    let (green, cache) = builder.finish();
    let interner = cache.unwrap().into_interner().unwrap();
    let root = ResolvedNode::new_root_with_resolver(green, interner);
    (root, errors)
}
