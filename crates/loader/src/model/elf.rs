//! Pure ELF and dynamic-linking values shared by both CPU backends.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    pub kind: u32,
    pub flags: u32,
    pub offset: u64,
    pub address: u64,
    pub file_size: u64,
    pub memory_size: u64,
    pub alignment: u64,
}

impl Segment {
    /// Whether the console maps the segment: `PT_LOAD` or `PT_SCE_RELRO`.
    pub fn loaded(self) -> bool {
        matches!(
            self.kind,
            crate::constants::PT_LOAD | crate::constants::PT_SCE_RELRO
        )
    }

    pub fn executable(self) -> bool {
        self.kind == crate::constants::PT_LOAD && self.flags & crate::constants::PF_X != 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    pub value: u64,
    pub size: u64,
    pub binding: u8,
    pub kind: u8,
    pub section: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Relocation {
    pub offset: u64,
    pub symbol: u32,
    pub kind: u32,
    pub addend: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DynamicInfo {
    pub entries: Vec<(i64, u64)>,
    pub needed: Vec<String>,
    pub module_names: Vec<String>,
    pub import_modules: Vec<SceIdentifier>,
    pub export_modules: Vec<SceIdentifier>,
    pub import_libraries: Vec<SceIdentifier>,
    pub export_libraries: Vec<SceIdentifier>,
    pub symbols: Vec<Symbol>,
    pub relocations: Vec<Relocation>,
    pub init_roots: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceIdentifier {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SymbolIdentity {
    pub nid: String,
    pub library: String,
    pub module: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportRecord {
    pub requester: String,
    pub slot: u64,
    pub nid: String,
    pub library: String,
    pub module: String,
    pub symbol_kind: u8,
    pub relocation_kind: u32,
    /// What the relocation adds to the symbol's address: a class's `vptr` is its vtable symbol
    /// plus 0x10, and that sum is what the slot must hold.
    pub addend: i64,
}

impl DynamicInfo {
    pub fn symbol_identity(&self, symbol: &Symbol) -> Result<SymbolIdentity, String> {
        let mut parts = symbol.name.split('#');
        let Some(nid) = parts.next().filter(|value| !value.is_empty()) else {
            return Err(format!("malformed symbol identity '{}'", symbol.name));
        };
        let Some(library_id) = parts.next().filter(|value| !value.is_empty()) else {
            return Err(format!("malformed symbol identity '{}'", symbol.name));
        };
        let Some(module_id) = parts.next().filter(|value| !value.is_empty()) else {
            return Err(format!("malformed symbol identity '{}'", symbol.name));
        };
        if parts.next().is_some() {
            return Err(format!("malformed symbol identity '{}'", symbol.name));
        }
        let (libraries, modules) = if symbol.section == crate::constants::SHN_UNDEF {
            (&self.import_libraries, &self.import_modules)
        } else {
            (&self.export_libraries, &self.export_modules)
        };
        Ok(SymbolIdentity {
            nid: nid.to_owned(),
            library: resolve_id(libraries, library_id, crate::constants::UNKNOWN_LIBRARY_ID),
            module: resolve_id(modules, module_id, crate::constants::UNKNOWN_MODULE_ID),
        })
    }

    pub fn imports(&self, requester: &str) -> Result<Vec<ImportRecord>, String> {
        let mut imports = Vec::new();
        for relocation in &self.relocations {
            let symbol = self
                .symbols
                .get(relocation.symbol as usize)
                .ok_or_else(|| {
                    format!(
                        "import slot {:#x} has symbol index {} out of range",
                        relocation.offset, relocation.symbol
                    )
                })?;
            if symbol.section != crate::constants::SHN_UNDEF || !symbol.name.contains('#') {
                continue;
            }
            let identity = self
                .symbol_identity(symbol)
                .map_err(|reason| format!("import slot {:#x}: {reason}", relocation.offset))?;
            imports.push(ImportRecord {
                requester: requester.to_owned(),
                slot: relocation.offset,
                nid: identity.nid,
                library: identity.library,
                module: identity.module,
                symbol_kind: symbol.kind,
                relocation_kind: relocation.kind,
                addend: relocation.addend.unwrap_or(0),
            });
        }
        imports.sort_by(|left, right| {
            (&left.requester, left.slot, &left.library, &left.nid).cmp(&(
                &right.requester,
                right.slot,
                &right.library,
                &right.nid,
            ))
        });
        imports.dedup();
        Ok(imports)
    }
}

fn resolve_id(values: &[SceIdentifier], id: &str, unknown: &str) -> String {
    values
        .iter()
        .find(|value| value.id == id)
        .map_or_else(|| format!("{unknown}{id}"), |value| value.name.clone())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElfImage {
    pub file: String,
    pub elf_type: u16,
    pub entry: u64,
    pub segments: Vec<Segment>,
    pub dynamic: DynamicInfo,
    pub eh_frame_roots: Vec<u64>,
    pub cies: Vec<crate::model::Cie>,
    pub fdes: Vec<crate::model::Fde>,
}

impl ElfImage {
    pub fn executable_segment(&self, address: u64) -> Option<Segment> {
        self.segments.iter().copied().find(|segment| {
            segment.executable()
                && address >= segment.address
                && address < segment.address.saturating_add(segment.file_size)
        })
    }
}
