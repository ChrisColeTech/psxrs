//! `Value::serialize`'s text: compact JSON, members in key order.
//!
//! reference-matched (AnyPS5 `libSceJson2/Export.cpp:2290-2440`, the library initialized by
//! `Initializer::initialize`, whose special-float formatting is off): integers in decimal;
//! a real as a `float`, its whole part (at most 2147483647; a NaN's is 2^63) and, when any is
//! not zero, six digits of its fraction, each the last digit of the fraction times ten, times
//! a hundred, and so on; strings and keys quoted with `\b \t \n \f \r \" \/ \\` and `\u00XX` for
//! other control bytes and 0x7f. rps5e (`ps5hle/src/json.rs:329-400`) writes `%f` and leaves
//! `/` alone; AnyPS5's digit-for-digit model of the console's routine is taken.

use super::tree::Tree;

pub(super) fn text(tree: &Tree) -> Vec<u8> {
    let mut out = Vec::new();
    value(tree, &mut out);
    out
}

fn value(tree: &Tree, out: &mut Vec<u8>) {
    match tree {
        Tree::Null => out.extend_from_slice(b"null"),
        Tree::Boolean(true) => out.extend_from_slice(b"true"),
        Tree::Boolean(false) => out.extend_from_slice(b"false"),
        Tree::Integer(value) => out.extend_from_slice(value.to_string().as_bytes()),
        Tree::Unsigned(value) => out.extend_from_slice(value.to_string().as_bytes()),
        Tree::Real(value) => real(*value, out),
        Tree::String(bytes) => quoted(bytes, out),
        Tree::Array(elements) => {
            out.push(b'[');
            for (index, element) in elements.iter().enumerate() {
                if index > 0 {
                    out.push(b',');
                }
                value(element, out);
            }
            out.push(b']');
        }
        Tree::Object(members) => {
            out.push(b'{');
            for (index, (key, member)) in members.iter().enumerate() {
                if index > 0 {
                    out.push(b',');
                }
                quoted(key, out);
                out.push(b':');
                value(member, out);
            }
            out.push(b'}');
        }
    }
}

fn real(value: f64, out: &mut Vec<u8>) {
    let mut magnitude = value as f32;
    let negative = magnitude < 0.0;
    if negative {
        magnitude = -magnitude;
    }
    let (whole, mut fraction) = if magnitude.is_nan() {
        (1 << 63, 0.0f32)
    } else if magnitude <= 2_147_483_648.0 {
        let whole = magnitude as u64;
        (whole, magnitude - whole as f32)
    } else {
        (2_147_483_647, 0.0)
    };
    let mut digits = [b'0'; 6];
    for digit in &mut digits {
        fraction *= 10.0;
        *digit = b'0' + (fraction as u32 % 10) as u8;
    }
    if negative {
        out.push(b'-');
    }
    out.extend_from_slice(whole.to_string().as_bytes());
    if digits.iter().any(|digit| *digit != b'0') {
        out.push(b'.');
        out.extend_from_slice(&digits);
    }
}

fn quoted(bytes: &[u8], out: &mut Vec<u8>) {
    out.push(b'"');
    for byte in bytes {
        match byte {
            0x08 => out.extend_from_slice(b"\\b"),
            b'\t' => out.extend_from_slice(b"\\t"),
            b'\n' => out.extend_from_slice(b"\\n"),
            0x0c => out.extend_from_slice(b"\\f"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'"' => out.extend_from_slice(b"\\\""),
            b'/' => out.extend_from_slice(b"\\/"),
            b'\\' => out.extend_from_slice(b"\\\\"),
            0..=0x1f | 0x7f => out.extend_from_slice(format!("\\u{byte:04x}").as_bytes()),
            _ => out.push(*byte),
        }
    }
    out.push(b'"');
}

#[cfg(test)]
mod tests {
    use super::{Tree, text};

    fn real(value: f64) -> String {
        String::from_utf8(text(&Tree::Real(value))).unwrap_or_default()
    }

    #[test]
    fn reals_are_written_as_the_console_writes_them() {
        assert_eq!(real(3.0), "3");
        assert_eq!(real(0.5), "0.500000");
        assert_eq!(real(-2.25), "-2.250000");
        assert_eq!(real(1e12), "2147483647");
        assert_eq!(real(f64::NAN), "9223372036854775808");
    }

    #[test]
    fn documents_are_compact_and_escaped() {
        let tree = Tree::Object(vec![
            (
                b"a/b".to_vec(),
                Tree::Array(vec![Tree::Null, Tree::Integer(-1)]),
            ),
            (b"t".to_vec(), Tree::String(b"q\"\n\x01\x7f".to_vec())),
            (b"u".to_vec(), Tree::Unsigned(u64::MAX)),
        ]);
        let expected = r#"{"a\/b":[null,-1],"t":"q\"\n\u0001\u007f","u":18446744073709551615}"#;
        assert_eq!(text(&tree), expected.as_bytes());
    }
}
