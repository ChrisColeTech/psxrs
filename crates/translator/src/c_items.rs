//! The runtime header as its top-level items, and the items one source needs (W-ABI). An
//! object's key covers the items its source names, the items those name, and so on, plus the
//! items no name reaches (directives other than `#define`, static asserts, macro-made
//! definitions); never the rest of the header. A new or changed helper changes only the keys of
//! the objects that use it.

use std::collections::{BTreeSet, HashMap};

use crate::c_tokens::{Line, is_identifier, lines};

/// One top-level item: a function, a declaration or a directive.
#[derive(Clone, Debug)]
pub struct Item {
    pub lines: Vec<Line>,
    /// A function definition (its body follows a `)`).
    pub function: bool,
    /// What it declares or defines; empty for an item every key includes.
    pub defines: Vec<String>,
    uses: BTreeSet<String>,
}

/// The header's items, and which define each name.
pub struct HeaderIndex {
    pub items: Vec<Item>,
    names: HashMap<String, Vec<usize>>,
}

impl HeaderIndex {
    pub fn new(header: &str) -> Result<Self, String> {
        let mut items = crate::c_split::split(lines(header)?)?;
        let macros: BTreeSet<String> = items
            .iter()
            .filter(|item| item.lines[0].directive.is_some())
            .flat_map(|item| item.defines.clone())
            .collect();
        for item in &mut items {
            // made by a macro (`##`, or a macro's name in a definition's place): its names are
            // not in its tokens, so every key includes it
            let pasted = item
                .lines
                .iter()
                .any(|line| line.tokens.iter().any(|t| t == "##"));
            let invoked = item.lines[0].directive.is_none()
                && !item.function
                && item.defines.iter().any(|name| macros.contains(name));
            if pasted || invoked {
                item.defines.clear();
            }
        }
        let mut names: HashMap<String, Vec<usize>> = HashMap::new();
        for (index, item) in items.iter().enumerate() {
            for name in &item.defines {
                names.entry(name.clone()).or_default().push(index);
            }
        }
        Ok(Self { items, names })
    }

    /// The key text of the items `source` needs, in header order.
    pub fn needed(&self, source: &[u8]) -> String {
        let mut wanted: Vec<bool> = self
            .items
            .iter()
            .map(|item| item.defines.is_empty())
            .collect();
        let mut queue: Vec<usize> = (0..self.items.len()).filter(|at| wanted[*at]).collect();
        let mut seen = BTreeSet::new();
        let mut add = |name: &str, queue: &mut Vec<usize>, wanted: &mut Vec<bool>| {
            if seen.insert(name.to_owned()) {
                for at in self.names.get(name).into_iter().flatten() {
                    if !wanted[*at] {
                        wanted[*at] = true;
                        queue.push(*at);
                    }
                }
            }
        };
        for name in identifiers(&String::from_utf8_lossy(source)) {
            add(name, &mut queue, &mut wanted);
        }
        while let Some(at) = queue.pop() {
            for name in &self.items[at].uses {
                add(name, &mut queue, &mut wanted);
            }
        }
        let chosen = self.items.iter().zip(wanted).filter(|(_, wanted)| *wanted);
        chosen.map(|(item, _)| key_text(item)).collect()
    }
}

/// An item as a key sees it: its tokens, one space apart, and each directive on its own line.
pub fn key_text(item: &Item) -> String {
    let mut out = String::new();
    for line in &item.lines {
        if line.directive.is_some() {
            out.push('\n');
        }
        for (at, token) in line.tokens.iter().enumerate() {
            let glued = line.function_like && at == 3;
            out.push_str(if at == 0 || glued { "" } else { " " });
            out.push_str(token);
        }
        out.push(if line.directive.is_some() { '\n' } else { ' ' });
    }
    out
}

fn identifiers(text: &str) -> impl Iterator<Item = &str> {
    let start = |c: char| crate::c_tokens::identifier_char(c, false);
    text.split(move |c: char| !start(c))
        .filter(|word| is_identifier(word))
}

/// One item of `lines`: what it declares or defines, and the names it uses.
pub(crate) fn item(lines: Vec<Line>, function: bool) -> Item {
    let tokens: Vec<&str> = lines
        .iter()
        .flat_map(|line| &line.tokens)
        .map(String::as_str)
        .collect();
    let defines = match lines[0].directive {
        Some(_) => match tokens.as_slice() {
            ["#", "define", name, ..] => vec![(*name).to_owned()],
            _ => Vec::new(),
        },
        None if tokens.first() == Some(&"_Static_assert") => Vec::new(),
        None => crate::c_declared::names(&tokens, function),
    };
    let uses = tokens
        .iter()
        .filter(|token| is_identifier(token) && !defines.iter().any(|name| name == *token))
        .map(|token| (*token).to_owned())
        .collect();
    Item {
        lines,
        function,
        defines,
        uses,
    }
}

#[cfg(test)]
#[path = "../tests/unit/c_items.rs"]
mod tests;
