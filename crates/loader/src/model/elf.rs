//! Pure ELF and dynamic-linking values shared by both CPU backends.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    pub kind: u32,
    pub flags: u32,
    pub offset: u64,
    pub address: u64,
    pub file_size: u64,
    pub memory_size: u64,
}

impl Segment {
    pub fn executable(self) -> bool {
        self.kind == crate::constants::PT_LOAD && self.flags & crate::constants::PF_X != 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    pub value: u64,
    pub size: u64,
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
    pub symbols: Vec<Symbol>,
    pub relocations: Vec<Relocation>,
    pub init_roots: Vec<u64>,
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
