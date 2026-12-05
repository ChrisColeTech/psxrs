//! libSceJson2, `sce::Json`: a C++ class library supplied by HLE.
//!
//! - **Objects the title embeds** keep the console's layout (`json2/layout.rs`): a `Value`
//!   is 0x20 bytes whose payload and type the getters point into; a `String`, `Array` or
//!   `Object` is one pointer; an `Initializer` is a flag; a `MemAllocator` is a vtable
//!   pointer, written by the base constructor and then replaced by the title's derived class.
//! - **Memory**: every text, container storage and link is taken from the title's allocator
//!   by calling `allocate` in that object's own vtable (`GuestCall::Function`) and handed
//!   back through `deallocate`; a failed allocation is reported through `notifyError`.
//! - **Documents are mutable**: parsed or built by the title (constructors, `set`,
//!   assignment, `Object::operator[]`, `Array::push_back`), copied deep, and serialized.
//!   Members keep their addresses while they live (linked storage, `json2/store.rs`).
//! - **State**: the document lives in the title's memory and is read back from there; the
//!   host keeps only the allocator and the null access callbacks.
//! - **Not supplied**: the functions Burst Re:Newal and GTA VI import are; every other import
//!   of the library stays unregistered and stops a run by its name.

mod build;
mod calls;
mod container_calls;
mod guest;
mod layout;
mod library;
mod serialize;
mod snapshot;
mod store;
mod string_calls;
mod text;
pub(crate) mod tree;
mod tree_text;
mod value_calls;
mod value_edits;
mod value_reads;
mod walk;

use std::sync::Arc;

use crate::{Args, Registry, RegistryError, Value};
use library::Library;

type Function = fn(&Library, &dyn Args) -> Result<u64, RegistryError>;

/// Registers `libSceJson2`.
pub fn register_json2(registry: &mut Registry) -> Result<(), RegistryError> {
    let library = Arc::new(Library::default());
    let tables: [&[(&str, &str, Function)]; 6] = [
        &calls::FUNCTIONS,
        &value_calls::FUNCTIONS,
        &value_reads::FUNCTIONS,
        &value_edits::FUNCTIONS,
        &string_calls::FUNCTIONS,
        &container_calls::FUNCTIONS,
    ];
    for (nid, name, function) in tables.into_iter().flatten().copied() {
        let library = Arc::clone(&library);
        registry.register(
            layout::LIBRARY,
            nid,
            name,
            Arc::new(move |args| function(&library, args).map(Value::Integer)),
        )?;
    }
    Ok(())
}
