// use cst::{lexer::SK, parser::parse};
// use proptest::{prelude::*, prop_assert, prop_assert_eq, prop_oneof, proptest};

// // Keywords are embedded in the regex so proptest never generates them —
// // no filter needed, no retry loop.
// fn arb_ident() -> impl Strategy<Value = String> {
//     "[a-eg-hj-km-np-tv-z][a-z0-9_]{0,7}"
//     // excludes first chars of all keywords: f(n), l(et), i(f), e(lse), w(hile), r(eturn)
//     // crude but avoids prop_filter entirely
// }

// fn arb_number() -> impl Strategy<Value = String> {
//     any::<u64>().prop_map(|n| n.to_string())
// }

// fn arb_binop() -> impl Strategy<Value = &'static str> {
//     prop_oneof![Just("+"), Just("-")]
// }

// fn arb_expr() -> impl Strategy<Value = String> {
//     let leaf = prop_oneof![arb_ident(), arb_number()];

//     leaf.prop_recursive(
//         2,  // max depth
//         8,  // desired total size — keep this low to avoid huge strings
//         2,  // expected branch count
//         |inner| {
//             prop_oneof![
//                 (inner.clone(), arb_binop(), inner.clone())
//                     .prop_map(|(l, op, r)| format!("{l} {op} {r}")),
//                 inner.clone().prop_map(|e| format!("({e})")),
//             ]
//         },
//     )
// }

// // Bounded charset covering everything the lexer recognises.
// // ".*" is unbounded — proptest grows it until tests take minutes.
// fn arb_source() -> impl Strategy<Value = String> {
//     "[a-zA-Z0-9 _+\\-*/=<>!(){}\\[\\].,;:\n\t]{0,24}"
// }

// proptest! {
//     #![proptest_config(ProptestConfig::with_cases(64))]

//     // 1. Never panics, always round-trips — any bounded input.
//     #[test]
//     fn round_trips_arbitrary_input(src in arb_source()) {
//         let (tree, _) = parse(&src);
//         prop_assert_eq!(tree.text().to_string(), src);
//     }

//     // 2. Generated valid exprs parse without errors.
//     #[test]
//     fn valid_expr_has_no_errors(src in arb_expr()) {
//         let (_, errors) = parse(&src);
//         prop_assert!(errors.is_empty(), "errors in {src:?}: {errors:?}");
//     }

//     // 3. Error nodes in the tree ↔ errors in the vec.
//     #[test]
//     fn error_nodes_match_error_vec(src in arb_source()) {
//         let (tree, errors) = parse(&src);
//         let has_error_node = tree.descendants().any(|n| n.kind() == SK::Error);
//         let has_error_vec  = !errors.is_empty();
//         prop_assert_eq!(has_error_node, has_error_vec,
//             "tree/errors mismatch for {:?}", src);
//     }
// }
