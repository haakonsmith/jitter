use cst::parser::parse;

#[test]
fn test_parse_expr() {
    insta::assert_debug_snapshot!(parse("1"));
    insta::assert_debug_snapshot!(parse("1 + 2"));
}

#[test]
fn test_parse_stmt() {
    insta::assert_debug_snapshot!(parse("let x = 1"));
    insta::assert_debug_snapshot!(parse("let x = 1;"));
    insta::assert_debug_snapshot!(parse("1"));
    insta::assert_debug_snapshot!(parse("x = 1 + 2"));
}

#[test]
fn test_parse_block() {
    insta::assert_debug_snapshot!(parse("{}"));
    insta::assert_debug_snapshot!(parse("{ 1 }"));
    insta::assert_debug_snapshot!(parse("{ let x = 1; }"));
    insta::assert_debug_snapshot!(parse("{ { let x = 1; } }"));
    insta::assert_debug_snapshot!(parse("{ {} {} {} { let x = 1; } }"));
}
