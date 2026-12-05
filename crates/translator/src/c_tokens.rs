//! The runtime header's C as lines of tokens, for the object keys (W-ABI): comments and
//! whitespace are not tokens, so they never change a key. It handles what the header uses:
//! identifiers, numbers, string and character literals, punctuators (longest first) and
//! directive lines, whose continuations are joined.

/// One logical line: a directive keeps its text for output; tokens are what a key sees.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Line {
    pub directive: Option<String>,
    pub tokens: Vec<String>,
    /// `#define NAME(` with no space: a function-like macro, which a key must tell apart.
    pub function_like: bool,
}

const PUNCTUATORS: [&str; 23] = [
    "...", "<<=", ">>=", "->", "++", "--", "<<", ">>", "<=", ">=", "==", "!=", "&&", "||", "*=",
    "/=", "%=", "+=", "-=", "&=", "^=", "|=", "##",
];

/// The logical lines of `text` that hold a token.
pub fn lines(text: &str) -> Result<Vec<Line>, String> {
    let joined = text.replace("\\\r\n", "").replace("\\\n", "");
    let mut out = Vec::new();
    for raw in strip_comments(&joined)?.lines() {
        let raw = raw.trim();
        let tokens = tokens(raw)?;
        if tokens.is_empty() {
            continue;
        }
        let directive = raw.starts_with('#').then(|| raw.to_owned());
        let function_like = directive.is_some() && is_function_like(raw, &tokens);
        out.push(Line {
            directive,
            tokens,
            function_like,
        });
    }
    Ok(out)
}

/// Whether a character can be in an identifier, or start one.
pub fn identifier_char(character: char, first: bool) -> bool {
    character == '_' || character.is_ascii_alphabetic() || (!first && character.is_ascii_digit())
}

pub fn is_identifier(token: &str) -> bool {
    token
        .chars()
        .next()
        .is_some_and(|first| identifier_char(first, true))
}

fn is_function_like(raw: &str, tokens: &[String]) -> bool {
    let [_, keyword, name, open, ..] = tokens else {
        return false;
    };
    let after = raw
        .split_once(keyword.as_str())
        .map(|(_, rest)| rest.trim_start());
    keyword == "define"
        && open == "("
        && after.is_some_and(|rest| rest.starts_with(&format!("{name}(")))
}

/// Comments become a space and keep their line breaks; literals are copied as they are.
fn strip_comments(text: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '"' | '\'' => {
                out.push(character);
                literal(&mut chars, character, &mut out)?;
            }
            '/' if chars.peek() == Some(&'/') => {
                while chars.peek().is_some_and(|next| *next != '\n') {
                    chars.next();
                }
                out.push(' ');
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                out.push(' ');
                let mut previous = ' ';
                loop {
                    let next = chars.next().ok_or("a comment that does not end")?;
                    if next == '\n' {
                        out.push('\n');
                    }
                    if previous == '*' && next == '/' {
                        break;
                    }
                    previous = next;
                }
            }
            _ => out.push(character),
        }
    }
    Ok(out)
}

/// Copies the rest of a literal opened by `quote`, escapes included.
fn literal(
    chars: &mut impl Iterator<Item = char>,
    quote: char,
    out: &mut String,
) -> Result<(), String> {
    let mut escaped = false;
    for character in chars.by_ref() {
        out.push(character);
        match character {
            '\n' => return Err(format!("a {quote} literal runs past its line")),
            '\\' if !escaped => escaped = true,
            _ if character == quote && !escaped => return Ok(()),
            _ => escaped = false,
        }
    }
    Err(format!("a {quote} literal that does not end"))
}

fn tokens(line: &str) -> Result<Vec<String>, String> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let character = chars[at];
        let start = at;
        if character.is_whitespace() {
            at += 1;
            continue;
        }
        if identifier_char(character, true) {
            while at < chars.len() && identifier_char(chars[at], false) {
                at += 1;
            }
        } else if character.is_ascii_digit()
            || (character == '.' && chars.get(at + 1).is_some_and(char::is_ascii_digit))
        {
            at += 1;
            while at < chars.len() {
                let exponent = matches!(chars[at - 1], 'e' | 'E' | 'p' | 'P');
                let sign = exponent && matches!(chars[at], '+' | '-');
                if !(identifier_char(chars[at], false) || chars[at] == '.' || sign) {
                    break;
                }
                at += 1;
            }
        } else if character == '"' || character == '\'' {
            at += 1;
            let mut escaped = false;
            while at < chars.len() && (escaped || chars[at] != character) {
                escaped = !escaped && chars[at] == '\\';
                at += 1;
            }
            if at == chars.len() {
                return Err(format!("an unended literal in `{line}`"));
            }
            at += 1;
        } else {
            let rest: String = chars[at..chars.len().min(at + 3)].iter().collect();
            let length = PUNCTUATORS
                .iter()
                .find(|punctuator| rest.starts_with(*punctuator))
                .map_or(1, |punctuator| punctuator.len());
            at += length;
        }
        out.push(chars[start..at].iter().collect());
    }
    Ok(out)
}
