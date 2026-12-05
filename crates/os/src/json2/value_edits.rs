//! `Value`'s constructors from data, assignment, `set`, `refer*` and `serialize`.
//!
//! reference-matched (AnyPS5 `libSceJson2/Export.cpp:1455-1472, 3417-3540, 3690-3711`): a
//! constructor makes a null root first, and a value the allocator cannot hold leaves it null;
//! assignment copies the whole document (deep), keeping the target's parent; `set(type)` of the
//! type the value has changes nothing, of another empties it into that type; `refer*` turns a
//! null value into an empty container and refuses any other type (by name here: the console
//! throws); `serialize(String&)` appends the text to the `String` and answers 0, or
//! NOT_INITIALIZED before `initialize`.

use super::Function;
use super::build::Build;
use super::guest::{head, word};
use super::layout::{NOT_INITIALIZED, OUT_OF_MEMORY, TYPE_ARRAY, TYPE_OBJECT, VALUE_PAYLOAD};
use super::library::{Library, failed};
use super::store::Kind;
use super::tree::Tree;
use super::value_calls::construct;
use super::{serialize, snapshot, text, walk};
use crate::{Args, RegistryError};

pub(super) const FUNCTIONS: [(&str, &str, Function); 10] = [
    ("UeuWT+yNdCQ", "_ZN3sce4Json5ValueC1Eb", from_boolean),
    ("0lLK8+kDqmE", "_ZN3sce4Json5ValueC1El", from_integer),
    ("sOmU4vnx3s0", "_ZN3sce4Json5ValueC1Ed", from_real),
    ("b9V6fmppLXY", "_ZN3sce4Json5ValueC1EPKc", from_text),
    (
        "3xUXnmUkXfo",
        "_ZN3sce4Json5ValueC1ERKNS0_6ObjectE",
        from_object,
    ),
    ("4zrm6VrgIAw", "_ZN3sce4Json5ValueaSERKS1_", assigned),
    (
        "IKQimvG9Wqs",
        "_ZN3sce4Json5Value3setENS0_9ValueTypeE",
        set_type,
    ),
    (
        "nM5XqdeXFPw",
        "_ZN3sce4Json5Value10referArrayEv",
        refer_array,
    ),
    (
        "-NxEk7XLkDY",
        "_ZN3sce4Json5Value11referObjectEv",
        refer_object,
    ),
    (
        "R7FDWtcN6f8",
        "_ZN3sce4Json5Value9serializeERNS0_6StringE",
        serialized,
    ),
];

fn integer(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

/// Makes the `Value` at `value` hold `tree` (its parent kept), giving its old blocks back;
/// false when the allocator ran out, the value unchanged.
pub(super) fn replace(
    lib: &Library,
    args: &dyn Args,
    value: u64,
    tree: &Tree,
) -> Result<bool, RegistryError> {
    let parent = word(args, value)?;
    let mut build = Build::new(lib, args);
    let Some(bytes) = build.value(tree, value, parent)? else {
        build.abandon()?;
        return Ok(false);
    };
    walk::clear(lib, args, value)?;
    args.write_memory(value + VALUE_PAYLOAD, &bytes[VALUE_PAYLOAD as usize..])?;
    Ok(true)
}

/// A constructor: a null root `Value` at the first argument, then `tree` if it fits.
fn construct_with(lib: &Library, args: &dyn Args, tree: &Tree) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    construct(lib, args, this)?;
    replace(lib, args, this, tree)?;
    Ok(this)
}

fn from_boolean(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    construct_with(lib, args, &Tree::Boolean(integer(args, 1) & 0xff != 0))
}

fn from_integer(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    construct_with(lib, args, &Tree::Integer(integer(args, 1) as i64))
}

fn from_real(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let bits = args.xmm(0).unwrap_or(0) as u64;
    construct_with(lib, args, &Tree::Real(f64::from_bits(bits)))
}

fn from_text(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let bytes = text::argument(args, integer(args, 1))?;
    construct_with(lib, args, &Tree::String(bytes))
}

/// `Value(const Object&)`: a copy of the object; an `Object` with no storage leaves it null.
fn from_object(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let storage = word(args, integer(args, 1))?;
    if storage == 0 {
        let this = integer(args, 0);
        construct(lib, args, this)?;
        return Ok(this);
    }
    let tree = snapshot::storage(args, Kind::Object, storage)?;
    construct_with(lib, args, &tree)
}

fn assigned(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let (this, other) = (integer(args, 0), integer(args, 1));
    if this != other {
        replace(lib, args, this, &snapshot::value(args, other)?)?;
    }
    Ok(this)
}

fn empty(kind: u64) -> Option<Tree> {
    Some(match kind {
        0 => Tree::Null,
        1 => Tree::Boolean(false),
        2 => Tree::Integer(0),
        3 => Tree::Unsigned(0),
        4 => Tree::Real(0.0),
        5 => Tree::String(Vec::new()),
        6 => Tree::Array(Vec::new()),
        7 => Tree::Object(Vec::new()),
        _ => return None,
    })
}

fn set_type(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let (this, kind) = (integer(args, 0), integer(args, 1) & 0xffff_ffff);
    let Some(tree) = empty(kind) else {
        return Err(failed("Value::set", format!("value type {kind}")));
    };
    if u64::from(head(args, this)?.0) != kind {
        replace(lib, args, this, &tree)?;
    }
    Ok(0)
}

fn refer(lib: &Library, args: &dyn Args, kind: u32) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    if head(args, this)?.0 == 0 {
        replace(
            lib,
            args,
            this,
            &empty(u64::from(kind)).unwrap_or(Tree::Null),
        )?;
    }
    match head(args, this)? {
        (found, payload) if found == kind && payload != 0 => Ok(payload),
        (found, _) => {
            let detail = format!("the value at {this:#x} has type {found}, not {kind}");
            Err(failed("Value::refer", detail))
        }
    }
}

fn refer_array(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    refer(lib, args, TYPE_ARRAY)
}

fn refer_object(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    refer(lib, args, TYPE_OBJECT)
}

fn serialized(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let (this, out) = (integer(args, 0), integer(args, 1));
    if out == 0 {
        return Err(failed(
            "Value::serialize",
            "no String to write to".to_owned(),
        ));
    }
    if !lib.initialized() {
        return Ok(NOT_INITIALIZED);
    }
    let mut bytes = text::of_string(args, out)?;
    bytes.extend_from_slice(&serialize::text(&snapshot::value(args, this)?));
    match text::assign(lib, args, out, &bytes)? {
        true => Ok(0),
        false => Ok(OUT_OF_MEMORY),
    }
}
