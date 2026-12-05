//! A document in the title's memory read back as a tree: what a copy, an assignment and a
//! serialization start from, so a `Value` copied into its own child is read whole first.

use super::guest::{head, word};
use super::layout::{
    MAX_DEPTH, OBJECT_LINK_KEY, TYPE_ARRAY, TYPE_BOOLEAN, TYPE_INTEGER, TYPE_NULL, TYPE_OBJECT,
    TYPE_REAL, TYPE_STRING, TYPE_UINTEGER,
};
use super::library::failed;
use super::store::{self, Kind};
use super::text;
use super::tree::Tree;
use crate::{Args, RegistryError};

/// The tree the `Value` at `value` holds.
pub(super) fn value(args: &dyn Args, value: u64) -> Result<Tree, RegistryError> {
    at_depth(args, value, 0)
}

fn at_depth(args: &dyn Args, value: u64, depth: usize) -> Result<Tree, RegistryError> {
    if depth > MAX_DEPTH {
        return Err(failed("Value", "nested deeper than a document".to_owned()));
    }
    let (kind, payload) = head(args, value)?;
    Ok(match kind {
        TYPE_NULL => Tree::Null,
        TYPE_BOOLEAN => Tree::Boolean(payload & 0xff != 0),
        TYPE_INTEGER => Tree::Integer(payload as i64),
        TYPE_UINTEGER => Tree::Unsigned(payload),
        TYPE_REAL => Tree::Real(f64::from_bits(payload)),
        TYPE_STRING => Tree::String(text::of_string(args, payload)?),
        TYPE_ARRAY | TYPE_OBJECT => {
            let kind = if kind == TYPE_ARRAY {
                Kind::Array
            } else {
                Kind::Object
            };
            let storage = if payload == 0 {
                0
            } else {
                word(args, payload)?
            };
            children(args, kind, storage, depth)?
        }
        other => {
            let detail = format!("the value at {value:#x} has type {other}");
            return Err(failed("Value", detail));
        }
    })
}

/// The array or object a storage holds (empty for none).
pub(super) fn storage(args: &dyn Args, kind: Kind, storage: u64) -> Result<Tree, RegistryError> {
    children(args, kind, storage, 0)
}

fn children(
    args: &dyn Args,
    kind: Kind,
    storage: u64,
    depth: usize,
) -> Result<Tree, RegistryError> {
    let links = store::links(args, storage)?;
    Ok(match kind {
        Kind::Array => {
            let mut elements = Vec::with_capacity(links.len());
            for link in links {
                elements.push(at_depth(args, kind.value(link), depth + 1)?);
            }
            Tree::Array(elements)
        }
        Kind::Object => {
            let mut members = Vec::with_capacity(links.len());
            for link in links {
                let key = text::of_string(args, link + OBJECT_LINK_KEY)?;
                members.push((key, at_depth(args, kind.value(link), depth + 1)?));
            }
            Tree::Object(members)
        }
    })
}
