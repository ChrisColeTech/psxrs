//! libSceJson2, `sce::Json`: a C++ class library supplied by HLE.
//!
//! - **Objects the title embeds** keep the console's layout (`json2/layout.rs`): a `Value`
//!   is 0x20 bytes whose payload and type the getters point into; an `Initializer` is a
//!   flag; a `MemAllocator` is a vtable pointer, written by the base constructor and then
//!   replaced by the title's derived class.
//! - **Memory**: every string, array and object block is taken from the title's allocator
//!   by calling `allocate` in that object's own vtable (`GuestCall::Function`) and handed
//!   back through `deallocate`; a failed allocation is reported through `notifyError`.
//! - **State**: the document lives in the title's memory and is read back from there; the
//!   host keeps only the allocator and the null access callbacks.
//! - **Not supplied**: the eighteen functions Burst Re:Newal imports are; every other
//!   import of the library stays unregistered and stops a run by its name.

mod build;
mod calls;
mod guest;
mod layout;
mod library;
pub(crate) mod tree;
mod tree_text;
mod value_calls;
mod walk;

use std::sync::Arc;

use crate::{Args, Registry, RegistryError, Value};
use library::Library;

type Function = fn(&Library, &dyn Args) -> Result<u64, RegistryError>;

const FUNCTIONS: [(&str, &str, Function); 18] = [
    (
        "-hJRce8wn1U",
        "_ZN3sce4Json12MemAllocatorC2Ev",
        calls::allocator_constructed,
    ),
    (
        "OcAgPxcq5Vk",
        "_ZN3sce4Json12MemAllocatorD2Ev",
        calls::allocator_destroyed,
    ),
    (
        "6qFqND4iwPA",
        "_ZN3sce4Json11InitializerC2Ev",
        calls::initializer_constructed,
    ),
    (
        "Cxwy7wHq4J0",
        "_ZN3sce4Json11Initializer10initializeEPKNS0_13InitParameterE",
        calls::initialize,
    ),
    (
        "PR5k1penBLM",
        "_ZN3sce4Json11Initializer9terminateEv",
        calls::terminate,
    ),
    (
        "S5JxQnoGF3E",
        "_ZN3sce4Json6Parser5parseERNS0_5ValueEPKcm",
        calls::parse,
    ),
    (
        "qBMjqyBn3OM",
        "_ZN3sce4Json5ValueC1Ev",
        value_calls::constructed,
    ),
    (
        "WTtYf+cNnXI",
        "_ZN3sce4Json5ValueD1Ev",
        value_calls::destroyed,
    ),
    (
        "FIjXN2TkuTs",
        "_ZN3sce4Json5Value5clearEv",
        value_calls::clear,
    ),
    (
        "RBw+4NukeGQ",
        "_ZNK3sce4Json5Value5countEv",
        value_calls::count,
    ),
    (
        "Xbl-LYVFNEE",
        "_ZN3sce4Json5Value21setNullAccessCallBackEPFRKS1_NS0_9ValueTypeEPS2_PvES6_",
        value_calls::set_callback,
    ),
    (
        "zTwZdI8AZ5Y",
        "_ZNK3sce4Json5Value10getBooleanEv",
        value_calls::boolean,
    ),
    (
        "DIxvoy7Ngvk",
        "_ZNK3sce4Json5Value10getIntegerEv",
        value_calls::integer_of,
    ),
    (
        "epJ6x2LV0kU",
        "_ZNK3sce4Json5Value9getStringEv",
        value_calls::string,
    ),
    (
        "HwDt5lD9Bfo",
        "_ZNK3sce4Json5ValueixEPKc",
        value_calls::member,
    ),
    (
        "XlWbvieLj2M",
        "_ZNK3sce4Json5ValueixEm",
        value_calls::element,
    ),
    (
        "L1KAkYWml-M",
        "_ZNK3sce4Json6String5c_strEv",
        value_calls::c_str,
    ),
    (
        "VbFjEs--uiA",
        "_ZNK3sce4Json6StringeqEPKc",
        value_calls::equals,
    ),
];

/// Registers `libSceJson2`.
pub fn register_json2(registry: &mut Registry) -> Result<(), RegistryError> {
    let library = Arc::new(Library::default());
    for (nid, name, function) in FUNCTIONS {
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
