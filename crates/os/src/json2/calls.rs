//! `MemAllocator`'s base constructor and destructor, `Initializer` and `Parser::parse`.
//!
//! reference-matched: `initialize` and `terminate`'s checks, their order and codes, the flag
//! byte, and a destructor that terminates (AnyPS5 `libSceJson2/Export.cpp:2807-2862`);
//! `parse`'s null arguments (rps5e `ps5hle/src/json.rs:930-960`), its empty text (AnyPS5
//! `Export.cpp:3742-3750`) and a value that keeps what it held when the text is refused
//! (rps5e, the same lines).

use super::Function;
use super::guest::{text, word};
use super::layout::{
    ALREADY_INITIALIZED, INVALID_ARGUMENT, MAX_TEXT, NOT_INITIALIZED, OUT_OF_MEMORY, PARSE_ERROR,
    STATIC_VTABLE,
};
use super::library::{Library, failed};
use super::tree;
use super::value_edits::replace;
use crate::{Args, RegistryError};

pub(super) const FUNCTIONS: [(&str, &str, Function); 8] = [
    (
        "-hJRce8wn1U",
        "_ZN3sce4Json12MemAllocatorC2Ev",
        allocator_constructed,
    ),
    (
        "OcAgPxcq5Vk",
        "_ZN3sce4Json12MemAllocatorD2Ev",
        allocator_destroyed,
    ),
    (
        "6qFqND4iwPA",
        "_ZN3sce4Json11InitializerC2Ev",
        initializer_constructed,
    ),
    (
        "cK6bYHf-Q5E",
        "_ZN3sce4Json11InitializerC1Ev",
        initializer_constructed,
    ),
    (
        "RujUxbr3haM",
        "_ZN3sce4Json11InitializerD1Ev",
        initializer_destroyed,
    ),
    (
        "Cxwy7wHq4J0",
        "_ZN3sce4Json11Initializer10initializeEPKNS0_13InitParameterE",
        initialize,
    ),
    (
        "PR5k1penBLM",
        "_ZN3sce4Json11Initializer9terminateEv",
        terminate,
    ),
    (
        "S5JxQnoGF3E",
        "_ZN3sce4Json6Parser5parseERNS0_5ValueEPKcm",
        parse,
    ),
];

fn integer(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

/// `MemAllocator::MemAllocator()`, the base object's constructor: the object's vtable is the
/// base class's until the title's own constructor replaces it. The base class's slots are
/// null: its `allocate` and `deallocate` are pure, and no title object keeps this vtable.
fn allocator_constructed(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    let table = lib.statics(args)? + STATIC_VTABLE;
    args.write_memory(this, &table.to_le_bytes())?;
    Ok(this)
}

/// `MemAllocator::~MemAllocator()`, the base object's destructor: the object is a base
/// object again, as in any C++ destructor.
fn allocator_destroyed(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    allocator_constructed(lib, args).map(|_| 0)
}

fn initializer_constructed(_: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    args.write_memory(this, &[0])?;
    Ok(this)
}

/// `Initializer::~Initializer()`: terminates the library if this initializer started it.
fn initializer_destroyed(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    terminate(lib, args).map(|_| 0)
}

fn flag(args: &dyn Args, initializer: u64) -> Result<bool, RegistryError> {
    let mut flag = [0];
    args.read_memory(initializer, &mut flag)?;
    Ok(flag[0] != 0)
}

/// `Initializer::initialize(const InitParameter*)`.
fn initialize(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let (this, parameter) = (integer(args, 0), integer(args, 1));
    if lib.initialized() || flag(args, this)? {
        return Ok(ALREADY_INITIALIZED);
    }
    if parameter == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    let allocator = word(args, parameter)?;
    if allocator == 0 {
        return Ok(OUT_OF_MEMORY);
    }
    let user = word(args, parameter + 8)?;
    args.write_memory(this, &[1])?;
    lib.state().allocator = Some((allocator, user));
    Ok(0)
}

/// `Initializer::terminate()`: the allocator and every null access callback are forgotten.
/// A `Value` that still owns blocks cannot be cleared afterwards (that stops by name).
fn terminate(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    if !lib.initialized() || !flag(args, this)? {
        return Ok(NOT_INITIALIZED);
    }
    args.write_memory(this, &[0])?;
    let mut state = lib.state();
    state.allocator = None;
    state.callbacks.clear();
    Ok(0)
}

/// `Parser::parse(Value&, const char*, size_t)`: the text becomes a document in memory from
/// the title's allocator, and the value holds it.
fn parse(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let (value, source, size) = (integer(args, 0), integer(args, 1), integer(args, 2));
    if value == 0 || source == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    if size == 0 {
        return Ok(PARSE_ERROR);
    }
    if size > MAX_TEXT {
        return Err(failed(
            "Parser::parse",
            format!("a text of {size:#x} bytes"),
        ));
    }
    if !lib.initialized() {
        return Ok(NOT_INITIALIZED);
    }
    let Some(document) = tree::parse(&text(args, source, size)?) else {
        return Ok(PARSE_ERROR);
    };
    match replace(lib, args, value, &document)? {
        true => Ok(0),
        false => Ok(OUT_OF_MEMORY),
    }
}
