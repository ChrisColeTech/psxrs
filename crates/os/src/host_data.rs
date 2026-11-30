//! Guest-visible data objects the runtime exports (the HLE libraries' LIB_OBJ surface).
//!
//! A PS4 image imports not only functions but data symbols: the stack canary, `__progname`,
//! the `Need_*` library markers, stdio objects, C++ ABI vtables and typeinfo, and libSceNet's
//! IPv6 constants. Each symbol gets its own writable guest storage, the way shadPS4 gives every
//! `LIB_OBJ` its own object (recorded by PS4Recomp `pkg/elfloader/hostdata.go:7-11`); the page
//! contents are facts from the references and carry their provenance in the wave doc.

/// How a data symbol's storage is initialized.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostDataInit {
    /// Fixed bytes copied into the storage.
    Bytes(&'static [u8]),
    /// The value is the address of the "eboot.bin" program-name string.
    PrognamePointer,
    /// Zeroed storage; the symbol's identity (a unique address) is the caller-visible behavior.
    Identity,
}

/// One exported data object: its library, import NID, plain name, byte size and initialization.
#[derive(Clone, Copy, Debug)]
pub struct HostDataSymbol {
    pub library: &'static str,
    pub nid: &'static str,
    pub name: &'static str,
    pub size: u32,
    pub init: HostDataInit,
}

/// The data object an import names, if the runtime exports one.
pub fn symbol(library: &str, nid: &str) -> Option<&'static HostDataSymbol> {
    crate::host_data_table::SYMBOLS
        .iter()
        .find(|symbol| symbol.library == library && symbol.nid == nid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host_data_table::SYMBOLS;

    #[test]
    fn every_data_symbol_is_unique_and_named() {
        let mut seen = std::collections::BTreeSet::new();
        for symbol in SYMBOLS {
            assert!(!symbol.library.is_empty());
            assert_eq!(symbol.nid.len(), 11, "{}", symbol.name);
            assert!(!symbol.name.is_empty());
            assert!(symbol.size > 0);
            assert!(seen.insert((symbol.library, symbol.nid)));
            if let HostDataInit::Bytes(bytes) = symbol.init {
                assert_eq!(bytes.len() as u32, symbol.size);
            }
        }
    }

    #[test]
    fn the_table_fits_the_lift_data_page() {
        // The lift runner commits one 0x1000 page; the fixed name string lives at 0xf00.
        let mut cursor = 0u32;
        for symbol in SYMBOLS {
            cursor += symbol.size;
            cursor = (cursor + 7) & !7;
        }
        assert!(cursor <= 0xf00, "layout ends at {cursor:#x}");
        assert!(0xf00 + 16 <= 0x1000);
    }

    #[test]
    fn lookup_finds_the_canary_and_the_program_name() {
        assert_eq!(
            symbol("libkernel", "f7uOxY9mM1U").map(|value| value.name),
            Some("__stack_chk_guard")
        );
        assert_eq!(
            symbol("libkernel", "djxxOmW6-aw").map(|value| value.init),
            Some(HostDataInit::PrognamePointer)
        );
        assert!(symbol("libkernel", "P330P3dFF68").is_none());
    }
}
