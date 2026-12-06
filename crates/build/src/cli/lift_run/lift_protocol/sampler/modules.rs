//! Names for samples outside the image: the loaded module a RIP is in (ntdll's waits, the C
//! runtime's copies, a driver, a lifted part's DLL) and the export at or below it
//! (`exports.rs`). The list is read again at each row, so a module loaded later is found; a
//! module keeps its index for the run, so a total's counts stay apart.

use super::exports::Exports;

/// The index of a RIP in no known module, or of no export below it.
pub(crate) const NO_MODULE: u16 = u16::MAX;
pub(crate) const NO_EXPORT: u32 = u32::MAX;

/// A module loaded now: its first byte, size, name and file.
pub(crate) struct Loaded {
    pub base: u64,
    pub bytes: u64,
    pub name: String,
    pub path: String,
}

#[derive(Default)]
pub(crate) struct Modules {
    /// First byte, end and name index, by first byte.
    ranges: Vec<(u64, u64, u16)>,
    names: Vec<String>,
    exports: Vec<Exports>,
}

impl Modules {
    /// The modules loaded now. A module seen for the first time has its exports read from its
    /// file by `read`.
    pub(crate) fn update(
        &mut self,
        loaded: impl IntoIterator<Item = Loaded>,
        read: impl Fn(&str) -> Exports,
    ) {
        self.ranges.clear();
        for module in loaded {
            let index = match self.names.iter().position(|known| *known == module.name) {
                Some(index) => index,
                None => {
                    self.exports.push(read(&module.path));
                    self.names.push(module.name);
                    self.names.len() - 1
                }
            };
            let index = u16::try_from(index).unwrap_or(NO_MODULE);
            let end = module.base.saturating_add(module.bytes);
            self.ranges.push((module.base, end, index));
        }
        self.ranges.sort_unstable();
    }

    /// The module `rip` is in and the export at or below it: `NO_MODULE` and `NO_EXPORT` when
    /// none.
    pub(crate) fn place(&self, rip: u64) -> (u16, u32) {
        let before = self.ranges.partition_point(|&(base, _, _)| base <= rip);
        let found = before.checked_sub(1).map(|at| self.ranges[at]);
        let Some((base, _, index)) = found.filter(|&(_, end, _)| rip < end) else {
            return (NO_MODULE, NO_EXPORT);
        };
        let exports = self.exports.get(usize::from(index));
        let rva = u32::try_from(rip - base).ok();
        let export = rva.and_then(|rva| exports?.at(rva));
        let export = export.and_then(|(at, _)| u32::try_from(at).ok());
        (index, export.unwrap_or(NO_EXPORT))
    }

    /// `module` or `module!export`.
    pub(crate) fn name(&self, (index, export): (u16, u32)) -> String {
        let module = self
            .names
            .get(usize::from(index))
            .map_or("?", String::as_str);
        let exports = self.exports.get(usize::from(index));
        match exports.filter(|_| export != NO_EXPORT) {
            Some(exports) => format!("{module}!{}", exports.name(export as usize)),
            None => module.to_owned(),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/sampler_modules.rs"]
mod tests;
