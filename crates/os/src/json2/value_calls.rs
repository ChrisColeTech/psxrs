//! `Value`'s and `String`'s functions.
//!
//! reference-matched (rps5e `ps5hle/src/json.rs:730-760, 818-828, 1161-1300, 1391-1445`): a
//! scalar getter answers the address of the payload inside the `Value`; a getter on another
//! type, a missing member and an element out of range ask the null access callback
//! (`callback(type, value, context)`, whose answer counts when it is a `Value` of the type
//! asked for, any type for a missing one) and otherwise answer the library's shared zero,
//! empty string or null `Value`; `count` is 0 for what is neither array nor object. The
//! callback belongs to a root `Value` and its checks are AnyPS5's (`libSceJson2/Export.cpp:
//! 3853-3866`); `String::operator==` with a null text is false (`Export.cpp:2935`).

use super::guest::{head, text, word};
use super::layout::{
    MAX_DEPTH, MAX_TEXT, NOT_INITIALIZED, STATIC_EMPTY_STRING, STATIC_NULL_VALUE, STATIC_ZERO,
    TYPE_BOOLEAN, TYPE_INTEGER, TYPE_NULL, TYPE_STRING, TYPE_UINTEGER, VALUE_PAYLOAD, value_bytes,
};
use super::library::Library;
use super::walk;
use crate::{Args, GuestCall, RegistryError};

/// A `Value` that has a parent cannot take a callback.
const NOT_A_ROOT: u64 = 0x8084_8104;

fn integer(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

pub(super) fn constructed(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    args.write_memory(this, &value_bytes(0, TYPE_NULL, 0))?;
    lib.state().callbacks.remove(&this);
    Ok(this)
}

pub(super) fn destroyed(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    walk::clear(lib, args, this)?;
    lib.state().callbacks.remove(&this);
    Ok(0)
}

pub(super) fn clear(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    walk::clear(lib, args, integer(args, 0)).map(|()| 0)
}

pub(super) fn count(_: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    walk::count(args, integer(args, 0))
}

/// `Value::setNullAccessCallBack(callback, context)`.
pub(super) fn set_callback(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let (this, callback, context) = (integer(args, 0), integer(args, 1), integer(args, 2));
    if word(args, this)? != 0 {
        return Ok(NOT_A_ROOT);
    }
    let mut state = lib.state();
    if state.allocator.is_none() {
        return Ok(NOT_INITIALIZED);
    }
    state.callbacks.insert(this, (callback, context));
    Ok(0)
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

pub(super) fn boolean(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    scalar(lib, args, &[TYPE_BOOLEAN], TYPE_BOOLEAN)
}

pub(super) fn integer_of(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    scalar(lib, args, &[TYPE_INTEGER, TYPE_UINTEGER], TYPE_INTEGER)
}

/// `Value::getString()`: the `String` the value holds.
pub(super) fn string(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    let held = |value: u64| -> Result<Option<u64>, RegistryError> {
        let (kind, payload) = head(args, value)?;
        Ok((kind == TYPE_STRING && payload != 0).then_some(payload))
    };
    if let Some(string) = held(this)? {
        return Ok(string);
    }
    if let Some(answer) = asked(lib, args, this, TYPE_STRING)?
        && let Some(string) = held(answer)?
    {
        return Ok(string);
    }
    Ok(lib.statics(args)? + STATIC_EMPTY_STRING)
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
pub(super) fn member(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let (this, key) = (integer(args, 0), integer(args, 1));
    let key = if key == 0 {
        Vec::new()
    } else {
        text(args, key, MAX_TEXT)?
    };
    let child = walk::member(args, this, &key)?;
    found(lib, args, this, child)
}

/// `Value::operator[](size_t) const`.
pub(super) fn element(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    let child = walk::element(args, this, integer(args, 1))?;
    found(lib, args, this, child)
}

/// `String::c_str()`: the text's address; the shared empty text for a `String` without one.
pub(super) fn c_str(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    match if this == 0 { 0 } else { word(args, this)? } {
        0 => Ok(lib.statics(args)? + STATIC_ZERO),
        text => Ok(text),
    }
}

/// `String::operator==(const char*) const`.
pub(super) fn equals(_: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let (this, other) = (integer(args, 0), integer(args, 1));
    if other == 0 {
        return Ok(0);
    }
    let same = walk::string_text(args, this)? == text(args, other, MAX_TEXT)?;
    Ok(u64::from(same))
}
