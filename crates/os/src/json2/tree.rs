//! A parsed document, before it is laid down in the title's memory.
//!
//! reference-matched (rps5e `ps5hle/src/json.rs:20-25, 85-327`): the text is RFC 8259 JSON
//! after an optional UTF-8 byte order mark and ends at a NUL byte; an integer without a sign
//! is unsigned, with one signed, and one that fits neither is a real, like every number with
//! a fraction or an exponent; of two members with one key the later stays, and members are
//! kept in key order; anything after the document but white space refuses it.

use super::layout::MAX_DEPTH;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Tree {
    Null,
    Boolean(bool),
    Integer(i64),
    Unsigned(u64),
    Real(f64),
    String(Vec<u8>),
    Array(Vec<Tree>),
    Object(Vec<(Vec<u8>, Tree)>),
}

pub(super) struct Reader<'a> {
    pub(super) text: &'a [u8],
    pub(super) at: usize,
}

/// The document `text` holds, or nothing when it is not one (also read by libSceNpTrophy2 for
/// a title's trophy definitions).
pub(crate) fn parse(text: &[u8]) -> Option<Tree> {
    let end = text.iter().position(|byte| *byte == 0);
    let text = &text[..end.unwrap_or(text.len())];
    let mark = [0xef, 0xbb, 0xbf];
    let at = if text.starts_with(&mark) { 3 } else { 0 };
    let mut reader = Reader { text, at };
    let tree = reader.value(0)?;
    reader.blank();
    (reader.at == text.len()).then_some(tree)
}

impl Reader<'_> {
    pub(super) fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn blank(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn word(&mut self, word: &[u8], tree: Tree) -> Option<Tree> {
        self.text.get(self.at..)?.starts_with(word).then(|| {
            self.at += word.len();
            tree
        })
    }

    /// Takes `byte` if it is next.
    fn take(&mut self, byte: u8) -> bool {
        let found = self.peek() == Some(byte);
        self.at += usize::from(found);
        found
    }

    fn value(&mut self, depth: usize) -> Option<Tree> {
        self.blank();
        match self.peek()? {
            b'n' => self.word(b"null", Tree::Null),
            b't' => self.word(b"true", Tree::Boolean(true)),
            b'f' => self.word(b"false", Tree::Boolean(false)),
            b'"' => self.string().map(Tree::String),
            b'[' if depth < MAX_DEPTH => self.array(depth),
            b'{' if depth < MAX_DEPTH => self.object(depth),
            b'-' | b'0'..=b'9' => self.number(),
            _ => None,
        }
    }

    fn array(&mut self, depth: usize) -> Option<Tree> {
        self.at += 1;
        let mut elements = Vec::new();
        self.blank();
        if self.take(b']') {
            return Some(Tree::Array(elements));
        }
        loop {
            elements.push(self.value(depth + 1)?);
            self.blank();
            if self.take(b']') {
                return Some(Tree::Array(elements));
            }
            if !self.take(b',') {
                return None;
            }
        }
    }

    fn object(&mut self, depth: usize) -> Option<Tree> {
        self.at += 1;
        let mut members: Vec<(Vec<u8>, Tree)> = Vec::new();
        self.blank();
        if self.take(b'}') {
            return Some(Tree::Object(members));
        }
        loop {
            self.blank();
            if self.peek() != Some(b'"') {
                return None;
            }
            let key = self.string()?;
            self.blank();
            if !self.take(b':') {
                return None;
            }
            let value = self.value(depth + 1)?;
            match members.binary_search_by(|(other, _)| other.cmp(&key)) {
                Ok(found) => members[found].1 = value,
                Err(place) => members.insert(place, (key, value)),
            }
            self.blank();
            if self.take(b'}') {
                return Some(Tree::Object(members));
            }
            if !self.take(b',') {
                return None;
            }
        }
    }

    fn digits(&mut self) -> usize {
        let start = self.at;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.at += 1;
        }
        self.at - start
    }

    fn number(&mut self) -> Option<Tree> {
        let start = self.at;
        let negative = self.take(b'-');
        // A leading zero stands alone.
        if !self.take(b'0') && self.digits() == 0 {
            return None;
        }
        let mut whole = true;
        if self.take(b'.') {
            whole = false;
            if self.digits() == 0 {
                return None;
            }
        }
        if self.take(b'e') || self.take(b'E') {
            whole = false;
            if !self.take(b'+') {
                self.take(b'-');
            }
            if self.digits() == 0 {
                return None;
            }
        }
        let text = std::str::from_utf8(&self.text[start..self.at]).ok()?;
        if whole && negative {
            if let Ok(value) = text.parse() {
                return Some(Tree::Integer(value));
            }
        } else if whole && let Ok(value) = text.parse() {
            return Some(Tree::Unsigned(value));
        }
        let value: f64 = text.parse().ok()?;
        value.is_finite().then_some(Tree::Real(value))
    }
}
