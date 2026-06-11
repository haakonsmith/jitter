use chumsky::{Parser, error::Rich, extra, input::ValueInput, span::SimpleSpan};
use lexer::Token;

pub trait TokenInput<'tokens, 'src>:
    ValueInput<'tokens, Token = Token<'src>, Span = SimpleSpan>
{
}

impl<'tokens, 'src, T> TokenInput<'tokens, 'src> for T where
    T: ValueInput<'tokens, Token = Token<'src>, Span = SimpleSpan>
{
}

pub trait TokenParser<'tokens, 'src, I, Node>:
    Parser<'tokens, I, Node, extra::Err<Rich<'tokens, Token<'src>>>> + Clone
where
    'src: 'tokens,
    I: TokenInput<'tokens, 'src>,
{
}

impl<'tokens, 'src: 'tokens, I, Node, T> TokenParser<'tokens, 'src, I, Node> for T
where
    I: TokenInput<'tokens, 'src>,
    T: Parser<'tokens, I, Node, extra::Err<Rich<'tokens, Token<'src>>>> + Clone,
{
}
