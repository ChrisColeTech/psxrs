//! The names a top-level C declaration or definition of the runtime header declares (W-ABI keys):
//! a function's name, variables, `typedef` names, tags and enum constants. It reads only the
//! forms the header writes; an item it finds no name in is in every key.

use crate::c_tokens::is_identifier;

const KEYWORDS: [&str; 16] = [
    "void", "int", "char", "long", "short", "float", "double", "unsigned", "signed", "const",
    "volatile", "static", "inline", "extern", "struct", "enum",
];
/// Words whose parenthesized group is not a parameter list.
const GROUPS: [&str; 5] = [
    "__attribute__",
    "__declspec",
    "__asm__",
    "_Alignas",
    "__extension__",
];

pub fn names(tokens: &[&str], function: bool) -> Vec<String> {
    let typedef = tokens.contains(&"typedef");
    let mut names = Vec::new();
    let (mut brace, mut paren, mut skip) = (0usize, 0usize, 0usize);
    let mut called = false;
    let mut in_enum = false;
    for (at, token) in tokens.iter().enumerate() {
        let previous = at.checked_sub(1).map(|before| tokens[before]);
        let next = tokens.get(at + 1).copied();
        match *token {
            "(" => {
                let grouped = previous.is_some_and(|word| GROUPS.contains(&word));
                if skip > 0 || grouped {
                    skip += 1;
                    continue;
                }
                let named = previous.filter(|word| name_like(word));
                if brace == 0
                    && paren == 0
                    && !called
                    && !typedef
                    && let Some(name) = named
                {
                    names.push(name.to_owned());
                    called = true;
                }
                paren += 1;
            }
            ")" if skip > 0 => skip -= 1,
            ")" => paren = paren.saturating_sub(1),
            "{" => {
                in_enum = brace == 0 && tokens[..at].contains(&"enum");
                brace += 1;
            }
            "}" => brace = brace.saturating_sub(1),
            _ if skip > 0 || !name_like(token) => {}
            _ if brace == 0 && paren == 0 => {
                let tag = matches!(previous, Some("struct" | "enum" | "union"));
                let declared = matches!(next, Some("=" | "," | ";" | "["));
                if (tag && next == Some("{")) || (declared && !function) {
                    names.push((*token).to_owned());
                }
            }
            // `typedef void (*Name)(...)`
            _ if typedef && brace == 0 && paren == 1 && previous == Some("*") => {
                if next == Some(")") {
                    names.push((*token).to_owned());
                }
            }
            _ if in_enum && brace == 1 && matches!(previous, Some("{" | ",")) => {
                names.push((*token).to_owned());
            }
            _ => {}
        }
    }
    names.dedup();
    names
}

fn name_like(token: &str) -> bool {
    is_identifier(token) && !KEYWORDS.contains(&token) && !GROUPS.contains(&token)
}
