//! The runtime header's lines cut into top-level items (W-ABI keys, `c_items.rs`).

use std::collections::BTreeSet;

use crate::c_items::{Item, item};
use crate::c_tokens::Line;

/// The items of `lines`, in order. An item ends at a top-level `;`, at the end of a function's
/// body, or before a top-level directive; a top-level line that starts with a function-like
/// macro's name (`LX_EXACT(...)`) is an item of its own.
pub fn split(lines: Vec<Line>) -> Result<Vec<Item>, String> {
    let mut items = Vec::new();
    let mut current: Vec<Line> = Vec::new();
    let (mut depth, mut body, mut last) = (0usize, false, String::new());
    let mut macros = BTreeSet::new();
    let push = |lines: Vec<Line>, function: bool, items: &mut Vec<Item>| {
        if !lines.is_empty() {
            items.push(item(lines, function));
        }
    };
    for line in lines {
        if line.function_like {
            macros.insert(line.tokens[2].clone());
        }
        let invocation = line
            .tokens
            .first()
            .is_some_and(|word| macros.contains(word));
        let braced = line.tokens.iter().any(|token| token == "{");
        if depth == 0 && current.is_empty() && invocation && !braced {
            push(vec![line], false, &mut items);
            continue;
        }
        if line.directive.is_some() {
            if depth == 0 {
                push(std::mem::take(&mut current), false, &mut items);
                push(vec![line], false, &mut items);
            } else {
                current.push(line);
            }
            continue;
        }
        let mut part = Vec::new();
        for token in line.tokens {
            let end = match token.as_str() {
                "{" => {
                    body |= depth == 0 && last == ")";
                    depth += 1;
                    None
                }
                "}" => {
                    depth = depth.checked_sub(1).ok_or("a `}` with no `{`")?;
                    (depth == 0 && body).then_some(true)
                }
                ";" if depth == 0 => Some(false),
                _ => None,
            };
            last.clone_from(&token);
            part.push(token);
            if let Some(function) = end {
                current.push(code(std::mem::take(&mut part)));
                push(std::mem::take(&mut current), function, &mut items);
                body = false;
            }
        }
        if !part.is_empty() {
            current.push(code(part));
        }
    }
    if depth != 0 {
        return Err("the header ends inside braces".to_owned());
    }
    push(current, false, &mut items);
    Ok(items)
}

fn code(tokens: Vec<String>) -> Line {
    Line {
        directive: None,
        tokens,
        function_like: false,
    }
}
