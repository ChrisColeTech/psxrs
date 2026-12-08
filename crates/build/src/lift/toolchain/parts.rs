//! Planning a lift output that is too large for one Windows image. A PE image cannot pass 2 GiB
//! (32-bit relative references) and a DLL exports at most 65,535 symbols, so a title whose
//! compiled chunks exceed one image is linked as parts: `lift-part-NN.dll`, each a run of
//! consecutive chunk objects within both limits, beside `lift-image.exe`. Each part exports its
//! functions by name and imports the others'; the Windows loader binds them when the program
//! starts, so the generated C, the objects and the runner are the same as for one image.

use std::path::PathBuf;

/// One compiled chunk: its object, the object's size, the guest functions it defines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    pub object: PathBuf,
    pub bytes: u64,
    pub functions: Vec<u64>,
}

/// One part: a DLL's name, objects and exported functions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    pub objects: Vec<PathBuf>,
    pub functions: Vec<u64>,
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Object bytes that still link as one image.
    pub single: u64,
    /// Object bytes per part.
    pub part: u64,
    /// Exported functions per part.
    pub functions: usize,
}

/// The parts for `units`, in order; empty when everything fits one image. A unit larger than a
/// part's limits gets a part of its own (the link then says whether it is too large).
pub fn plan(units: &[Unit], limits: Limits) -> Vec<Part> {
    // A Mach-O dylib has neither the 2 GiB nor the 65,535-export limit, so one dylib is the
    // first cut (docs/13 §4.6); the several-dylib fallback for `adrp`'s ±4 GiB reach is not
    // built yet, so the parts path stays Windows-only.
    if cfg!(not(windows)) {
        let _ = (units, limits);
        return Vec::new();
    }
    let total: u64 = units.iter().map(|unit| unit.bytes).sum();
    if total <= limits.single {
        return Vec::new();
    }
    let mut parts: Vec<Part> = Vec::new();
    let mut bytes = 0u64;
    for unit in units {
        let fits = parts.last().is_some_and(|part| {
            bytes + unit.bytes <= limits.part
                && part.functions.len() + unit.functions.len() <= limits.functions
        });
        if !fits {
            parts.push(Part {
                name: format!("lift-part-{:02}", parts.len()),
                objects: Vec::new(),
                functions: Vec::new(),
            });
            bytes = 0;
        }
        if let Some(part) = parts.last_mut() {
            part.objects.push(unit.object.clone());
            part.functions.extend(&unit.functions);
            bytes += unit.bytes;
        }
    }
    parts
}

/// A module-definition file: the image's file name and the symbols it exports.
pub fn definition(file: &str, executable: bool, symbols: &[String]) -> String {
    let kind = if executable { "NAME" } else { "LIBRARY" };
    let mut text = format!("{kind} {file}\nEXPORTS\n");
    for symbol in symbols {
        text.push_str(symbol);
        text.push('\n');
    }
    text
}

/// The exported symbols of a part: the lifted functions' C names.
pub fn symbols(part: &Part) -> Vec<String> {
    part.functions
        .iter()
        .map(|address| format!("f_{address:x}"))
        .collect()
}

#[cfg(test)]
#[path = "../tests/parts.rs"]
mod tests;
