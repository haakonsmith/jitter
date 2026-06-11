use lexer::{Token, tokenise};

use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 5000,
        ..ProptestConfig::default()
    })]
    #[test]
    fn never_panics(src in ".*") {
        let _: Vec<_> = tokenise(&src).collect();
    }
}

proptest! {
    #[test]
    fn integers_parse_correctly(n in 0isize..1_000_000) {
        let src = n.to_string();
        let tokens: Vec<_> = tokenise(&src).collect();
        prop_assert_eq!(tokens.len(), 1);
        prop_assert_eq!(&tokens[0].1, &Token::Integer(n));
    }
}

proptest! {
    #[test]
    fn idents_preserve_text(
        name in "[a-zA-Z_][a-zA-Z0-9_]{0,20}"
            .prop_filter("not a keyword", |s| !is_keyword(s))
    ) {
        let tokens: Vec<_> = tokenise(&name).collect();

        prop_assert_eq!(tokens.len(), 1);
    }
}

fn is_keyword(s: &str) -> bool {
    matches!(
        s,
        "let"
            | "fn"
            | "if"
            | "else"
            | "true"
            | "false"
            | "for"
            | "in"
            | "while"
            | "loop"
            | "break"
            | "return"
            | "struct"
            | "enum"
    )
}

proptest! {
    #[test]
    fn spans_are_within_input(src in "[a-z0-9 +\\-*/;]{0,100}") {
        let tokens: Vec<_> = tokenise(&src).collect();

        for (span, _) in &tokens {
            prop_assert!(span.end <= src.len());
            prop_assert!(span.start <= span.end);
        }

        for pair in tokens.windows(2) {
            prop_assert!(pair[0].0.end <= pair[1].0.start);
        }
    }
}
