//! `Object`'s and `Array`'s functions: an 8-byte object pointing to a storage of links
//! (`layout.rs`); an `Object` the title holds itself has a storage of its own, one inside a
//! `Value` belongs to that `Value`.
//!
//! reference-matched (AnyPS5 `libSceJson2/Export.cpp:2184-2200, 3098-3150, 3265-3299`): an
//! `Object` constructs with an empty storage; copies and assignment copy every member (deep);
//! `operator[](const String&)` answers the member, inserting a null one in key order when
//! there is none; `push_back` copies the value to the end and does nothing for an `Array`
//! with no storage; `size` of one is 0, and `back` of one is the shared null `Value`. When the
//! allocator has nothing to give, the title was told through `notifyError`: a constructed
//! `Object` has no storage, a `push_back` adds nothing and a new member is the shared null
//! `Value` (AnyPS5's answers). Two things have no defined answer and stop by name: a member
//! asked of an `Object` without storage (made while the allocator was out) and `back` of an
//! empty `Array` (the console reads its list head).

use super::Function;
use super::build::Build;
use super::guest::word;
use super::layout::STATIC_NULL_VALUE;
use super::library::{Library, failed};
use super::store::{self, Kind, Place};
use super::tree::Tree;
use super::{snapshot, text, walk};
use crate::{Args, RegistryError};

pub(super) const FUNCTIONS: [(&str, &str, Function); 9] = [
    ("OJPTonqdg0I", "_ZN3sce4Json6ObjectC1Ev", constructed),
    ("a+W7HHlwpBs", "_ZN3sce4Json6ObjectC1ERKS1_", copied),
    ("5JmzZt8twAo", "_ZN3sce4Json6ObjectD1Ev", destroyed),
    ("urOpESTBZmo", "_ZN3sce4Json6ObjectaSERKS1_", assigned),
    ("oH8aBmLU+fc", "_ZN3sce4Json6Object5clearEv", cleared),
    (
        "ERuf9y0DY84",
        "_ZN3sce4Json6ObjectixERKNS0_6StringE",
        member,
    ),
    (
        "zQtLRTqceMY",
        "_ZN3sce4Json5Array9push_backERKNS0_5ValueE",
        push_back,
    ),
    ("bAM9Qwofus0", "_ZNK3sce4Json5Array4backEv", back),
    ("rQGJeNjOuUk", "_ZNK3sce4Json5Array4sizeEv", size),
];

fn integer(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

/// Gives the `Object` at `this` a storage of its own holding `tree` (none if it does not fit).
fn make(lib: &Library, args: &dyn Args, this: u64, tree: &Tree) -> Result<u64, RegistryError> {
    let mut build = Build::new(lib, args);
    let storage = match build.storage(tree, 0)? {
        Some(storage) => storage,
        None => {
            build.abandon()?;
            0
        }
    };
    args.write_memory(this, &storage.to_le_bytes())?;
    Ok(this)
}

fn constructed(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    make(lib, args, integer(args, 0), &Tree::Object(Vec::new()))
}

fn copied(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let other = word(args, integer(args, 1))?;
    let tree = snapshot::storage(args, Kind::Object, other)?;
    make(lib, args, integer(args, 0), &tree)
}

fn destroyed(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    let storage = word(args, this)?;
    if storage != 0 {
        walk::empty(lib, args, Kind::Object, storage)?;
        lib.release(args, storage)?;
        args.write_memory(this, &0u64.to_le_bytes())?;
    }
    Ok(0)
}

fn assigned(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let (this, other) = (integer(args, 0), integer(args, 1));
    if this == other {
        return Ok(this);
    }
    let tree = snapshot::storage(args, Kind::Object, word(args, other)?)?;
    let storage = word(args, this)?;
    if storage == 0 {
        return make(lib, args, this, &tree);
    }
    let mut build = Build::new(lib, args);
    let Some(links) = build.links(&tree, store::owner(args, storage)?)? else {
        build.abandon()?;
        return Ok(this);
    };
    walk::empty(lib, args, Kind::Object, storage)?;
    for link in links {
        store::append(args, storage, link)?;
    }
    Ok(this)
}

fn cleared(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let storage = word(args, integer(args, 0))?;
    if storage != 0 {
        walk::empty(lib, args, Kind::Object, storage)?;
    }
    Ok(0)
}

/// `Object::operator[](const String&)`.
fn member(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    let storage = word(args, this)?;
    if storage == 0 {
        let detail = format!("the Object at {this:#x} has no storage (the allocator was out)");
        return Err(failed("Object::operator[]", detail));
    }
    let key = text::of_string(args, integer(args, 1))?;
    let previous = match store::place(args, storage, &key)? {
        Place::Found(link) => return Ok(Kind::Object.value(link)),
        Place::After(previous) => previous,
    };
    let mut build = Build::new(lib, args);
    let owner = store::owner(args, storage)?;
    let Some(link) = build.link(Kind::Object, Some(&key), &Tree::Null, owner)? else {
        build.abandon()?;
        return Ok(lib.statics(args)? + STATIC_NULL_VALUE);
    };
    store::insert(args, storage, previous, link)?;
    Ok(Kind::Object.value(link))
}

fn push_back(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let storage = word(args, integer(args, 0))?;
    if storage == 0 {
        return Ok(0);
    }
    let tree = snapshot::value(args, integer(args, 1))?;
    let mut build = Build::new(lib, args);
    let owner = store::owner(args, storage)?;
    match build.link(Kind::Array, None, &tree, owner)? {
        Some(link) => store::append(args, storage, link)?,
        None => build.abandon()?,
    }
    Ok(0)
}

fn back(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    let storage = word(args, this)?;
    if storage == 0 {
        return Ok(lib.statics(args)? + STATIC_NULL_VALUE);
    }
    match store::links(args, storage)?.last() {
        Some(link) => Ok(Kind::Array.value(*link)),
        None => Err(failed(
            "Array::back",
            format!("the Array at {this:#x} is empty"),
        )),
    }
}

fn size(_: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    store::count(args, word(args, integer(args, 0))?)
}
