//! Turns what `ld.lld` links into a console's module: its type, the types of the symbols it
//! imports (a compiler gives an undefined symbol none), and a dynamic table that says which
//! library each of the names' letters is.

const PT_DYNAMIC: u32 = 2;
const DT_HASH: u64 = 4;
const DT_STRTAB: u64 = 5;
const DT_SYMTAB: u64 = 6;
const IMPORT_MODULE: u64 = 0x6100_000f;
const EXPORT_MODULE: u64 = 0x6100_000d;
const IMPORT_LIBRARY: u64 = 0x6100_0015;
const EXPORT_LIBRARY: u64 = 0x6100_0013;
const OBJECT: u8 = 1;
const FUNCTION: u8 = 2;

fn u16_at(elf: &[u8], at: usize) -> usize {
    usize::from(u16::from_le_bytes(elf[at..at + 2].try_into().unwrap()))
}

fn u32_at(elf: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(elf[at..at + 4].try_into().unwrap())
}

fn u64_at(elf: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(elf[at..at + 8].try_into().unwrap())
}

fn put(elf: &mut [u8], at: usize, value: u64) {
    elf[at..at + 8].copy_from_slice(&value.to_le_bytes());
}

/// Where each program header is.
fn headers(elf: &[u8]) -> Vec<usize> {
    let (start, count) = (u64_at(elf, 0x20) as usize, u16_at(elf, 0x38));
    (0..count).map(|index| start + index * 56).collect()
}

/// Where the file holds an address.
fn offset(elf: &[u8], address: u64) -> usize {
    let found = headers(elf).into_iter().find_map(|header| {
        let (at, size) = (u64_at(elf, header + 16), u64_at(elf, header + 32));
        let inside = u32_at(elf, header) == 1 && (at..at + size).contains(&address);
        inside.then(|| u64_at(elf, header + 8) + address - at)
    });
    found.unwrap() as usize
}

fn text(elf: &[u8], at: usize) -> String {
    let bytes = elf[at..].iter().take_while(|byte| **byte != 0);
    String::from_utf8(bytes.copied().collect()).unwrap()
}

/// `imports` and `exports` name libraries (`K` or `L`); `data` names the imported objects.
pub fn console(
    mut elf: Vec<u8>,
    kind: u16,
    imports: &[(char, &str)],
    exports: &[(char, &str)],
    data: &[&str],
) -> Vec<u8> {
    elf[0x10..0x12].copy_from_slice(&kind.to_le_bytes());
    let dynamic = headers(&elf)
        .into_iter()
        .find(|header| u32_at(&elf, *header) == PT_DYNAMIC)
        .unwrap();
    let start = u64_at(&elf, dynamic + 8) as usize;
    let mut entries: Vec<(u64, u64)> = (0..)
        .map(|index| start + index * 16)
        .map(|at| (u64_at(&elf, at), u64_at(&elf, at + 8)))
        .take_while(|entry| entry.0 != 0)
        .collect();
    let value = |tag| entries.iter().find(|entry| entry.0 == tag).unwrap().1;
    let strings = offset(&elf, value(DT_STRTAB));
    let symbols = offset(&elf, value(DT_SYMTAB));
    let count = u32_at(&elf, offset(&elf, value(DT_HASH)) + 4) as usize;
    let mut names = Vec::new();
    for symbol in (0..count).map(|index| symbols + index * 24) {
        let at = u32_at(&elf, symbol);
        let name = text(&elf, strings + at as usize);
        if u16_at(&elf, symbol + 6) == 0 && name.contains('#') {
            let object = data.iter().any(|one| name.starts_with(one));
            elf[symbol + 4] = elf[symbol + 4] & 0xf0 | if object { OBJECT } else { FUNCTION };
        }
        names.push((name, u64::from(at)));
    }
    for (list, tags) in [
        (imports, [IMPORT_MODULE, IMPORT_LIBRARY]),
        (exports, [EXPORT_MODULE, EXPORT_LIBRARY]),
    ] {
        for (letter, library) in list {
            let (_, name) = names.iter().find(|(name, _)| name == library).unwrap();
            let id = u64::from(*letter as u8 - b'A');
            entries.extend(tags.map(|tag| (tag, id << 48 | name)));
        }
    }
    entries.push((0, 0));
    elf.resize(elf.len().next_multiple_of(16), 0);
    put(&mut elf, dynamic + 8, 0);
    let (at, size) = (elf.len() as u64, entries.len() as u64 * 16);
    for (tag, value) in entries {
        elf.extend(tag.to_le_bytes());
        elf.extend(value.to_le_bytes());
    }
    put(&mut elf, dynamic + 8, at);
    put(&mut elf, dynamic + 32, size);
    put(&mut elf, dynamic + 40, size);
    elf
}
