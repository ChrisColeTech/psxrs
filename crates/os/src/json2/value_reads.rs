//! `Value`'s getters and `operator[]`.
//!
//! reference-matched (rps5e `ps5hle/src/json.rs:730-760, 1161-1300, 1391-1445`; AnyPS5
//! `libSceJson2/Export.cpp:3604-3631`): a scalar getter answers the address of the payload
//! inside the `Value`; a getter on another type, a missing member and an element out of range
//! ask the null access callback (`callback(type, value, context)`, whose answer counts when it
//! is a `Value` of the type asked for, any type for a missing one) and otherwise answer the
//! library's shared zero, empty `String`, `Array` or `Object`, or null `Value`; `getType`
//! answers the type as it is.

use super::Function;
use super::guest::{head, word};
use super::layout::{
    MAX_DEPTH, STATIC_EMPTY_ARRAY, STATIC_EMPTY_OBJECT, STATIC_EMPTY_STRING, STATIC_NULL_VALUE,
    STATIC_ZERO, TYPE_ARRAY, TYPE_BOOLEAN, TYPE_INTEGER, TYPE_NULL, TYPE_OBJECT, TYPE_REAL,
    TYPE_STRING, TYPE_UINTEGER, VALUE_PAYLOAD,
};
use super::library::Library;
use super::{text, walk};
use crate::{Args, GuestCall, RegistryError};

pub(super) const FUNCTIONS: [(&str, &str, Function); 9] = [
    ("zTwZdI8AZ5Y", "_ZNK3sce4Json5Value10getBooleanEv", boolean),
    (
        "DIxvoy7Ngvk",
        "_ZNK3sce4Json5Value10getIntegerEv",
        integer_of,
    ),
    ("3qrge7L-AU4", "_ZNK3sce4Json5Value7getRealEv", real),
    ("epJ6x2LV0kU", "_ZNK3sce4Json5Value9getStringEv", string),
    ("ONT8As5R1ug", "_ZNK3sce4Json5Value8getArrayEv", array),
    ("IlsmvBtMkak", "_ZNK3sce4Json5Value9getObjectEv", object),
    ("SHtAad20YYM", "_ZNK3sce4Json5Value7getTypeEv", kind_of),
    ("HwDt5lD9Bfo", "_ZNK3sce4Json5ValueixEPKc", member),
    ("XlWbvieLj2M", "_ZNK3sce4Json5ValueixEm", element),
];

fn integer(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

/// The title's answer for an access of type `wanted` that `value` cannot serve, if its root
/// has a callback and the answer is usable.
fn asked(
    lib: &Library,
    args: &dyn Args,
    value: u64,
    wanted: u32,
) -> Result<Option<u64>, RegistryError> {
    let mut root = value;
    for _ in 0..=MAX_DEPTH {
        match word(args, root)? {
            0 => break,
            parent => root = parent,
        }
    }
    let callback = lib.state().callbacks.get(&root).copied();
    let Some((entry, context)) = callback.filter(|(entry, _)| *entry != 0) else {
        return Ok(None);
    };
    let arguments = [u64::from(wanted), value, context, 0];
    let answer = args
        .guest_call(GuestCall::Function { entry, arguments })?
        .value;
    if answer == 0 {
        return Ok(None);
    }
    let usable = wanted == TYPE_NULL || head(args, answer)?.0 == wanted;
    Ok(usable.then_some(answer))
}

fn scalar(
    lib: &Library,
    args: &dyn Args,
    kinds: &[u32],
    wanted: u32,
) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    if kinds.contains(&head(args, this)?.0) {
        return Ok(this + VALUE_PAYLOAD);
    }
    match asked(lib, args, this, wanted)? {
        Some(answer) => Ok(answer + VALUE_PAYLOAD),
        None => Ok(lib.statics(args)? + STATIC_ZERO),
    }
}

fn boolean(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    scalar(lib, args, &[TYPE_BOOLEAN], TYPE_BOOLEAN)
}

fn integer_of(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    scalar(lib, args, &[TYPE_INTEGER, TYPE_UINTEGER], TYPE_INTEGER)
}

fn real(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    scalar(lib, args, &[TYPE_REAL], TYPE_REAL)
}

/// The `String`, `Array` or `Object` a `Value` of type `kind` holds: its own, the callback's
/// answer's, or the library's shared empty one at `shared`.
fn held(lib: &Library, args: &dyn Args, kind: u32, shared: u64) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    let own = |value: u64| -> Result<Option<u64>, RegistryError> {
        let (found, payload) = head(args, value)?;
        Ok((found == kind && payload != 0).then_some(payload))
    };
    if let Some(payload) = own(this)? {
        return Ok(payload);
    }
    if let Some(answer) = asked(lib, args, this, kind)?
        && let Some(payload) = own(answer)?
    {
        return Ok(payload);
    }
    Ok(lib.statics(args)? + shared)
}

fn string(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    held(lib, args, TYPE_STRING, STATIC_EMPTY_STRING)
}

fn array(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    held(lib, args, TYPE_ARRAY, STATIC_EMPTY_ARRAY)
}

fn object(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    held(lib, args, TYPE_OBJECT, STATIC_EMPTY_OBJECT)
}

fn kind_of(_: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    head(args, integer(args, 0)).map(|(kind, _)| u64::from(kind))
}

fn found(
    lib: &Library,
    args: &dyn Args,
    this: u64,
    child: Option<u64>,
) -> Result<u64, RegistryError> {
    if let Some(child) = child {
        return Ok(child);
    }
    match asked(lib, args, this, TYPE_NULL)? {
        Some(answer) => Ok(answer),
        None => Ok(lib.statics(args)? + STATIC_NULL_VALUE),
    }
}

/// `Value::operator[](const char*) const`.
fn member(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    let key = text::argument(args, integer(args, 1))?;
    let child = walk::member(args, this, &key)?;
    found(lib, args, this, child)
}

/// `Value::operator[](size_t) const`.
fn element(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    let child = walk::element(args, this, integer(args, 1))?;
    found(lib, args, this, child)
}
