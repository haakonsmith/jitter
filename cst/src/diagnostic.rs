//! Bridge from the parser's structural `ParseError` to miette diagnostics.
//!
//! The parser stays format-agnostic — it carries simple `Range<usize>` spans
//! and typed `ParseErrorKind` variants. This module is the one place that
//! depends on miette, mapping each kind to a `Diagnostic` variant with its
//! own code, help text, and labels.

use std::sync::Arc;

use cstree::Syntax;
use miette::{Diagnostic, NamedSource, SourceSpan};
use thiserror::Error;

use crate::lexer::SyntaxKind as SK;
use crate::parser::{ExpectedSet, Found, ParseError, ParseErrorKind};

fn span(r: std::ops::Range<usize>) -> SourceSpan {
    (r.start, r.end.saturating_sub(r.start)).into()
}

/// One miette variant per `ParseErrorKind`. Each gets its own diagnostic code
/// and help text so downstream tooling (LSP, JSON output, terminal renderer)
/// can present errors uniformly.
#[derive(Debug, Diagnostic, Error)]
pub enum ParseDiagnostic {
    #[error("expected {expected}, found {found}")]
    #[diagnostic(
        code(parse::expected),
        help("an atom is a number, identifier, or parenthesised expression"),
    )]
    Expected {
        expected: ExpectedSet,
        found: Found,
        #[source_code]
        src: Arc<NamedSource<String>>,
        #[label("expected {expected} here")]
        primary: SourceSpan,
    },

    #[error("missing closing `{}`", expected_closer.static_text().unwrap_or("?"))]
    #[diagnostic(
        code(parse::unmatched_delimiter),
        help("did you forget the closing delimiter for this opener?"),
    )]
    UnmatchedDelimiter {
        expected_closer: SK,
        found: Found,
        #[source_code]
        src: Arc<NamedSource<String>>,
        #[label("expected closer here")]
        primary: SourceSpan,
        #[label("opener is here")]
        opener: SourceSpan,
    },

    #[error("unrecognised character `{0}`")]
    #[diagnostic(code(parse::unknown_char))]
    UnknownChar(
        char,
        #[source_code] Arc<NamedSource<String>>,
        #[label("not part of any token")] SourceSpan,
    ),

    #[error("unexpected {0} after expression")]
    #[diagnostic(
        code(parse::trailing_tokens),
        help("did the previous expression end earlier than you intended?"),
    )]
    TrailingTokens(
        Found,
        #[source_code] Arc<NamedSource<String>>,
        #[label("not part of the preceding expression")] SourceSpan,
    ),
}

impl ParseDiagnostic {
    /// Lift a parser-side `ParseError` into a miette diagnostic, attaching
    /// the shared source so labels can be rendered.
    pub fn from_parse_error(src: Arc<NamedSource<String>>, e: ParseError) -> Self {
        let primary = span(e.primary);
        match e.kind {
            ParseErrorKind::Expected { expected, found } => ParseDiagnostic::Expected {
                expected,
                found,
                src,
                primary,
            },
            ParseErrorKind::UnmatchedDelimiter {
                expected_closer,
                found,
                opener,
            } => ParseDiagnostic::UnmatchedDelimiter {
                expected_closer,
                found,
                src,
                primary,
                opener: span(opener),
            },
            ParseErrorKind::UnknownChar(c) => ParseDiagnostic::UnknownChar(c, src, primary),
            ParseErrorKind::TrailingTokens(found) => {
                ParseDiagnostic::TrailingTokens(found, src, primary)
            }
        }
    }
}

/// Convenience: convert a whole batch in one go, sharing the same source Arc.
pub fn into_diagnostics(
    src: Arc<NamedSource<String>>,
    errors: Vec<ParseError>,
) -> Vec<ParseDiagnostic> {
    errors
        .into_iter()
        .map(|e| ParseDiagnostic::from_parse_error(src.clone(), e))
        .collect()
}
