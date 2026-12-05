//! `String`'s functions: an 8-byte object the title may hold itself, pointing to a text block
//! from the title's allocator (`layout.rs`).
//!
//! reference-matched (AnyPS5 `libSceJson2/Export.cpp:2922-2935`): a null text constructs the
//! empty `String`; assignment from a `String` with the same text changes nothing; `length` is
//! the text's byte count; `c_str` of a `String` without a text is the shared empty text;
//! `operator==` with a null text is false. psxrs's empty `String` points nowhere (AnyPS5 makes
//! an empty block); no call tells the two apart.

use super::Function;
use super::guest::word;
use super::layout::{STATIC_ZERO, TEXT_HEADER};
use super::library::Library;
use super::text;
use crate::{Args, RegistryError};

pub(super) const FUNCTIONS: [(&str, &str, Function); 7] = [
    ("qSmqLXXCPas", "_ZN3sce4Json6StringC1Ev", constructed),
    ("9KUZFjI1IxA", "_ZN3sce4Json6StringC1EPKc", from_text),
    ("cG1VE2HMl6c", "_ZN3sce4Json6StringD1Ev", destroyed),
    ("cn9svYGWKDQ", "_ZN3sce4Json6StringaSERKS1_", assigned),
    ("EUH+EmT-v9E", "_ZNK3sce4Json6String6lengthEv", length),
    ("L1KAkYWml-M", "_ZNK3sce4Json6String5c_strEv", c_str),
    ("VbFjEs--uiA", "_ZNK3sce4Json6StringeqEPKc", equals),
];

fn integer(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

fn constructed(_: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    args.write_memory(this, &0u64.to_le_bytes())?;
    Ok(this)
}

/// `String(const char*)`: a copy of the text; one the allocator cannot hold leaves it empty
/// (the title was told through `notifyError`).
fn from_text(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    let bytes = text::argument(args, integer(args, 1))?;
    let pointer = text::make(lib, args, &bytes)?.unwrap_or(0);
    args.write_memory(this, &pointer.to_le_bytes())?;
    Ok(this)
}

fn destroyed(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    text::release(lib, args, word(args, this)?)?;
    args.write_memory(this, &0u64.to_le_bytes())?;
    Ok(0)
}

fn assigned(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let (this, other) = (integer(args, 0), integer(args, 1));
    if this != other && word(args, this)? != word(args, other)? {
        let bytes = text::of_string(args, other)?;
        text::assign(lib, args, this, &bytes)?;
    }
    Ok(this)
}

fn length(_: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    match word(args, integer(args, 0))? {
        0 => Ok(0),
        pointer => word(args, pointer - TEXT_HEADER),
    }
}

/// `String::c_str()`: the text's address; the shared empty text for a `String` without one.
fn c_str(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    match if this == 0 { 0 } else { word(args, this)? } {
        0 => Ok(lib.statics(args)? + STATIC_ZERO),
        text => Ok(text),
    }
}

/// `String::operator==(const char*) const`.
fn equals(_: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let (this, other) = (integer(args, 0), integer(args, 1));
    if other == 0 {
        return Ok(0);
    }
    let same = text::of_string(args, this)? == text::argument(args, other)?;
    Ok(u64::from(same))
}
