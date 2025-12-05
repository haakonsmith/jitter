use pest_typed::TypedParser;
use pest_typed_derive::TypedParser;

pub use pest;

#[derive(TypedParser)]
#[grammar = "grammar.pest"] // relative to project `src`
#[emit_rule_reference]
pub struct JitterParser;

#[cfg(test)]
mod tests {
    use super::*;
    use pest::Parser;

    #[test]
    fn test_parse() {
        let unparsed_file = "1 + 2";

        let parse_tree =
            JitterParser::try_parse::<pairs::expr>(&unparsed_file).expect("unsuccessful parse");
        println!("parse tree = {:#?}", parse_tree);

        // println!("Size {}", parse_tree.len());
        // for pair in parse_tree {
        //     println!("{}", pair.as_str());
        // }

        assert!(false);

        // assert_eq!(file)

        // ...
    }
}
