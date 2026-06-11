use std::collections::HashMap;
use std::fmt::Write as _;
use ungrammar::{Grammar, Rule};

// Rules whose top-level is all tokens — generated as SK-kind wrappers, not
// CST node structs. No SK variant is created for them.
const TOKEN_GROUPS: &[&str] = &["BinOp", "AssignOp", "UnaryOp"];

fn workspace_root() -> std::path::PathBuf {
    // CARGO_MANIFEST_DIR is baked in at compile time pointing to xtask/
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_owned()
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("codegen") => codegen(),
        cmd => {
            eprintln!("Unknown command: {:?}", cmd);
            eprintln!("Usage: cargo xtask codegen");
            std::process::exit(1);
        }
    }
}

// ── token string → SK variant name ──────────────────────────────────────────

fn token_to_sk(name: &str) -> &'static str {
    match name {
        "+" => "Plus",
        "-" => "Minus",
        "*" => "Multiply",
        "/" => "Divide",
        "=" => "Equals",
        "+=" => "AddEquals",
        "-=" => "MinusEquals",
        "*=" => "MultiplyEquals",
        "/=" => "DivideEquals",
        "->" => "Arrow",
        "=>" => "FatArrow",
        "(" => "LParen",
        ")" => "RParen",
        "{" => "LBrace",
        "}" => "RBrace",
        "[" => "LBracket",
        "]" => "RBracket",
        "." => "Dot",
        "," => "Comma",
        ";" => "Semicolon",
        ":" => "Colon",
        "!" => "Bang",
        "<" => "LessThan",
        ">" => "GreaterThan",
        "<=" => "LessThanOrEqual",
        ">=" => "GreaterThanOrEqual",
        "==" => "BoolEquals",
        "!=" => "NotEquals",
        "let" => "Let",
        "fn" => "Fn",
        "if" => "If",
        "else" => "Else",
        "while" => "While",
        "for" => "For",
        "in" => "In",
        "loop" => "Loop",
        "return" => "Return",
        "break" => "Break",
        "struct" => "Struct",
        "enum" => "Enum",
        "match" => "Match",
        "true" => "True",
        "false" => "False",
        "_" => "Underscore",
        "ident" => "Ident",
        "number" => "Number",
        other => panic!("No SK mapping for token {:?}", other),
    }
}

// ── rule classification ──────────────────────────────────────────────────────

fn is_node_alt(_grammar: &Grammar, rule: &Rule) -> bool {
    matches!(rule, Rule::Alt(alts) if alts.iter().all(|r| matches!(r, Rule::Node(_))))
}

fn is_token_group(name: &str) -> bool {
    TOKEN_GROUPS.contains(&name)
}

// ── slot extraction ──────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
enum Multiplicity {
    One,
    Optional,
    Many,
}

#[derive(Debug)]
#[allow(dead_code)]
enum Slot {
    /// Child CST node (has its own SK node kind).
    Node {
        label: String,
        type_name: String,
        mult: Multiplicity,
    },
    /// Child that is a token-group rule (BinOp, AssignOp, UnaryOp).
    TokenGroup {
        label: String,
        rule_name: String,
        #[allow(dead_code)]
        mult: Multiplicity,
    },
    /// Plain token child accessed by SK variant.
    Token {
        label: String,
        sk_name: String,
        #[allow(dead_code)]
        mult: Multiplicity,
    },
}

fn collect_slots(grammar: &Grammar, rule: &Rule, mult: Multiplicity, slots: &mut Vec<Slot>) {
    match rule {
        Rule::Labeled { label, rule } => {
            collect_labeled(grammar, label, rule, mult, slots);
        }
        Rule::Seq(items) => {
            for item in items {
                collect_slots(grammar, item, mult, slots);
            }
        }
        Rule::Alt(alts) => {
            for alt in alts {
                collect_slots(grammar, alt, mult, slots);
            }
        }
        Rule::Opt(inner) => {
            collect_slots(grammar, inner, Multiplicity::Optional, slots);
        }
        Rule::Rep(inner) => {
            collect_slots(grammar, inner, Multiplicity::Many, slots);
        }
        Rule::Node(_) | Rule::Token(_) => {}
    }
}

fn collect_labeled(
    grammar: &Grammar,
    label: &str,
    rule: &Rule,
    outer_mult: Multiplicity,
    slots: &mut Vec<Slot>,
) {
    match rule {
        Rule::Node(n) => {
            let type_name = grammar[*n].name.clone();
            if is_token_group(&type_name) {
                slots.push(Slot::TokenGroup {
                    label: label.to_owned(),
                    rule_name: type_name,
                    mult: outer_mult,
                });
            } else {
                slots.push(Slot::Node {
                    label: label.to_owned(),
                    type_name,
                    mult: outer_mult,
                });
            }
        }
        Rule::Token(t) => {
            slots.push(Slot::Token {
                label: label.to_owned(),
                sk_name: token_to_sk(&grammar[*t].name).to_owned(),
                mult: outer_mult,
            });
        }
        Rule::Opt(inner) => {
            collect_labeled(grammar, label, inner, Multiplicity::Optional, slots);
        }
        Rule::Rep(inner) => {
            collect_labeled(grammar, label, inner, Multiplicity::Many, slots);
        }
        // Labeled complex rule — recurse to find nested labels
        other => collect_slots(grammar, other, outer_mult, slots),
    }
}

// ── code generation ──────────────────────────────────────────────────────────

fn gen_struct(grammar: &Grammar, name: &str, rule: &Rule) -> String {
    let mut buf = String::new();
    let mut slots = Vec::new();
    collect_slots(grammar, rule, Multiplicity::One, &mut slots);

    // How many times we've seen each child type (for nth-child disambiguation).
    let mut node_seen: HashMap<String, usize> = HashMap::new();

    writeln!(buf, "#[derive(Debug, Clone)]").unwrap();
    writeln!(buf, "pub struct {name}(pub ResolvedNode<SK>);").unwrap();
    writeln!(buf).unwrap();
    writeln!(buf, "impl {name} {{").unwrap();
    writeln!(buf, "    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {{").unwrap();
    writeln!(
        buf,
        "        (node.kind() == SK::{name}).then_some(Self(node.clone()))"
    )
    .unwrap();
    writeln!(buf, "    }}").unwrap();
    writeln!(
        buf,
        "    pub fn syntax(&self) -> &ResolvedNode<SK> {{ &self.0 }}"
    )
    .unwrap();

    for slot in &slots {
        match slot {
            Slot::Node {
                label,
                type_name,
                mult,
            } => {
                let nth = *node_seen.entry(type_name.clone()).or_insert(0);
                *node_seen.get_mut(type_name).unwrap() += 1;

                match mult {
                    Multiplicity::Many => {
                        writeln!(
                            buf,
                            "    pub fn {label}<'s>(&'s self) -> impl Iterator<Item = {type_name}> + 's {{"
                        )
                        .unwrap();
                        writeln!(
                            buf,
                            "        self.0.children().filter_map({type_name}::cast)"
                        )
                        .unwrap();
                        writeln!(buf, "    }}").unwrap();
                    }
                    _ => {
                        writeln!(
                            buf,
                            "    pub fn {label}(&self) -> Option<{type_name}> {{"
                        )
                        .unwrap();
                        if nth == 0 {
                            writeln!(
                                buf,
                                "        self.0.children().find_map({type_name}::cast)"
                            )
                            .unwrap();
                        } else {
                            writeln!(
                                buf,
                                "        self.0.children().filter_map({type_name}::cast).nth({nth})"
                            )
                            .unwrap();
                        }
                        writeln!(buf, "    }}").unwrap();
                    }
                }
            }
            Slot::TokenGroup {
                label,
                rule_name,
                mult: _,
            } => {
                writeln!(buf, "    pub fn {label}(&self) -> Option<{rule_name}> {{").unwrap();
                writeln!(buf, "        self.0.children_with_tokens()").unwrap();
                writeln!(buf, "            .filter_map(|e| e.into_token())").unwrap();
                writeln!(
                    buf,
                    "            .find_map(|t| {rule_name}::cast(t.kind()))"
                )
                .unwrap();
                writeln!(buf, "    }}").unwrap();
            }
            Slot::Token {
                label,
                sk_name,
                mult: _,
            } => {
                writeln!(
                    buf,
                    "    pub fn {label}_token(&self) -> Option<&ResolvedToken<SK>> {{"
                )
                .unwrap();
                writeln!(buf, "        self.0.children_with_tokens()").unwrap();
                writeln!(buf, "            .filter_map(|e| e.into_token())").unwrap();
                writeln!(buf, "            .find(|t| t.kind() == SK::{sk_name})").unwrap();
                writeln!(buf, "    }}").unwrap();
            }
        }
    }

    writeln!(buf, "}}").unwrap();
    buf
}

fn gen_enum(grammar: &Grammar, name: &str, rule: &Rule) -> String {
    let alts = match rule {
        Rule::Alt(alts) => alts,
        _ => unreachable!(),
    };
    let variants: Vec<&str> = alts
        .iter()
        .map(|r| match r {
            Rule::Node(n) => grammar[*n].name.as_str(),
            _ => unreachable!("non-node in node-alt"),
        })
        .collect();

    let mut buf = String::new();
    writeln!(buf, "#[derive(Debug, Clone)]").unwrap();
    writeln!(buf, "pub enum {name} {{").unwrap();
    for v in &variants {
        writeln!(buf, "    {v}({v}),").unwrap();
    }
    writeln!(buf, "}}").unwrap();
    writeln!(buf).unwrap();
    writeln!(buf, "impl {name} {{").unwrap();
    writeln!(buf, "    pub fn cast(node: &ResolvedNode<SK>) -> Option<Self> {{").unwrap();
    writeln!(buf, "        match node.kind() {{").unwrap();
    for v in &variants {
        writeln!(buf, "            SK::{v} => Some({name}::{v}({v}(node.clone()))),").unwrap();
    }
    writeln!(buf, "            _ => None,").unwrap();
    writeln!(buf, "        }}").unwrap();
    writeln!(buf, "    }}").unwrap();
    writeln!(buf, "    pub fn syntax(&self) -> &ResolvedNode<SK> {{").unwrap();
    writeln!(buf, "        match self {{").unwrap();
    for v in &variants {
        writeln!(buf, "            {name}::{v}(n) => n.syntax(),").unwrap();
    }
    writeln!(buf, "        }}").unwrap();
    writeln!(buf, "    }}").unwrap();
    writeln!(buf, "}}").unwrap();
    buf
}

fn gen_token_group(grammar: &Grammar, name: &str, rule: &Rule) -> String {
    fn collect_token_sks(grammar: &Grammar, rule: &Rule, sks: &mut Vec<String>) {
        match rule {
            Rule::Token(t) => sks.push(token_to_sk(&grammar[*t].name).to_owned()),
            Rule::Alt(alts) => alts.iter().for_each(|r| collect_token_sks(grammar, r, sks)),
            _ => {}
        }
    }
    let mut sks = Vec::new();
    collect_token_sks(grammar, rule, &mut sks);

    let mut buf = String::new();
    writeln!(buf, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]").unwrap();
    writeln!(buf, "pub struct {name}(pub SK);").unwrap();
    writeln!(buf).unwrap();
    writeln!(buf, "impl {name} {{").unwrap();
    writeln!(buf, "    pub fn cast(kind: SK) -> Option<Self> {{").unwrap();
    let pats = sks
        .iter()
        .map(|s| format!("SK::{s}"))
        .collect::<Vec<_>>()
        .join(" | ");
    writeln!(buf, "        matches!(kind, {pats}).then_some(Self(kind))").unwrap();
    writeln!(buf, "    }}").unwrap();
    writeln!(buf, "    pub fn kind(self) -> SK {{ self.0 }}").unwrap();
    writeln!(buf, "}}").unwrap();
    buf
}

// ── entry point ──────────────────────────────────────────────────────────────

fn codegen() {
    let root = workspace_root();
    let grammar_src = std::fs::read_to_string(root.join("jitter.ungram"))
        .expect("jitter.ungram not found at workspace root");
    let grammar: Grammar = grammar_src.parse().expect("failed to parse grammar");

    let mut out = String::new();
    out.push_str("// @generated — run `cargo xtask codegen` to regenerate. Do not edit manually.\n\n");
    out.push_str("#![allow(dead_code)]\n\n");
    // Always import both — generated code uses ResolvedToken for labeled token accessors.
    out.push_str("#[allow(unused_imports)]\n");
    out.push_str("use cstree::syntax::{ResolvedNode, ResolvedToken};\n");
    out.push_str("use crate::lexer::SK;\n\n");

    let mut node_kinds: Vec<String> = Vec::new();

    for node in grammar.iter() {
        let data = &grammar[node];
        let item = if is_token_group(&data.name) {
            gen_token_group(&grammar, &data.name, &data.rule)
        } else {
            node_kinds.push(data.name.clone());
            if is_node_alt(&grammar, &data.rule) {
                gen_enum(&grammar, &data.name, &data.rule)
            } else {
                gen_struct(&grammar, &data.name, &data.rule)
            }
        };
        out.push_str(&item);
        out.push('\n');
    }

    let out_path = root.join("cst/src/generated/nodes.rs");
    std::fs::create_dir_all(out_path.parent().unwrap()).unwrap();
    std::fs::write(&out_path, &out).expect("failed to write nodes.rs");
    eprintln!("wrote {}", out_path.display());

    eprintln!("\nNode kinds to add to SK enum in cst/src/lexer.rs (if missing):");
    for k in &node_kinds {
        eprintln!("  {k},");
    }
}
