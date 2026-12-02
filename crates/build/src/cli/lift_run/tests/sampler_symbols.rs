use super::*;

const BASE: u64 = 0x1_8000_0000;
const TEXT: u32 = 0x1000;
const DATA: u32 = 0x9000;

/// A symbol record: a name (inline when it fits in 8 bytes), value, section, class and aux count.
fn record(
    name: &str,
    strings: &mut Vec<u8>,
    value: u32,
    section: i16,
    class: u8,
    aux: u8,
) -> Vec<u8> {
    let mut bytes = Vec::new();
    if name.len() <= 8 {
        let mut inline = [0u8; 8];
        inline[..name.len()].copy_from_slice(name.as_bytes());
        bytes.extend(inline);
    } else {
        bytes.extend([0u8; 4]);
        bytes.extend((strings.len() as u32 + 4).to_le_bytes());
        strings.extend(name.as_bytes());
        strings.push(0);
    }
    bytes.extend(value.to_le_bytes());
    bytes.extend(section.to_le_bytes());
    bytes.extend(0x20u16.to_le_bytes());
    bytes.extend([class, aux]);
    bytes
}

/// A PE32+ image with a code section and a data section, and its symbols after the headers.
fn image() -> Vec<u8> {
    let mut strings = Vec::new();
    let mut table = Vec::new();
    table.extend(record(".text", &mut strings, 0, 1, 3, 1));
    table.extend([0u8; 18]); // the section symbol's aux record
    table.extend(record("f_140000020", &mut strings, 0x10, 1, 2, 0));
    table.extend(record("lx_cond", &mut strings, 0x40, 1, 3, 0));
    table.extend(record("f_140000080", &mut strings, 0x60, 1, 2, 0));
    table.extend(record("main", &mut strings, 0x200, 1, 2, 0));
    table.extend(record("f_14000aaaa", &mut strings, 0x8, 2, 2, 0)); // in data: not code
    table.extend(record("f_14000bbbb", &mut strings, 0x60, 1, 105, 0)); // another class
    let symbols = 8u32;
    let mut bytes = vec![0u8; 0x400];
    bytes[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
    let coff = 0x84;
    bytes[coff + 2..coff + 4].copy_from_slice(&2u16.to_le_bytes());
    bytes[coff + 8..coff + 12].copy_from_slice(&0x400u32.to_le_bytes());
    bytes[coff + 12..coff + 16].copy_from_slice(&symbols.to_le_bytes());
    bytes[coff + 16..coff + 18].copy_from_slice(&0xf0u16.to_le_bytes());
    let optional = coff + 20;
    bytes[optional..optional + 2].copy_from_slice(&0x20bu16.to_le_bytes());
    bytes[optional + 24..optional + 32].copy_from_slice(&BASE.to_le_bytes());
    let sections = optional + 0xf0;
    for (index, (name, address, size, flags)) in [
        (".text", TEXT, 0x300u32, 0x6000_0020u32),
        (".data", DATA, 0x100, 0xc000_0040),
    ]
    .into_iter()
    .enumerate()
    {
        let at = sections + index * 40;
        bytes[at..at + name.len()].copy_from_slice(name.as_bytes());
        bytes[at + 8..at + 12].copy_from_slice(&size.to_le_bytes());
        bytes[at + 12..at + 16].copy_from_slice(&address.to_le_bytes());
        bytes[at + 36..at + 40].copy_from_slice(&flags.to_le_bytes());
    }
    bytes.extend(table);
    bytes.extend((strings.len() as u32 + 4).to_le_bytes());
    bytes.extend(strings);
    bytes
}

fn symbols() -> Symbols {
    let bytes = image();
    let layout = layout(&bytes[..0x400]).expect("layout");
    Symbols::read(&layout, &bytes[layout.table_at as usize..]).expect("symbols")
}

#[test]
fn the_headers_give_the_table_and_the_code_section() {
    let bytes = image();
    let layout = layout(&bytes[..0x400]).expect("layout");
    assert_eq!(layout.base, BASE);
    assert_eq!(layout.table_at, 0x400);
    assert_eq!(layout.symbols, 8);
    let text = BASE + u64::from(TEXT);
    assert_eq!(layout.code, vec![(text, text + 0x300, 1)]);
    assert_eq!(layout.sections, vec![text, BASE + u64::from(DATA)]);
}

/// A lifted function's host address, and any address inside it, gives its `f_` name's guest
/// address; the runner's functions keep their names; data and other libraries are outside.
#[test]
fn a_known_functions_offset_gives_its_lifted_name() {
    let symbols = symbols();
    let text = BASE + u64::from(TEXT);
    assert_eq!(symbols.len(), 4);
    assert_eq!(symbols.place(text + 0x10), Place::Lifted(0x1_4000_0020));
    assert_eq!(symbols.place(text + 0x3f), Place::Lifted(0x1_4000_0020));
    assert_eq!(symbols.place(text + 0x60), Place::Lifted(0x1_4000_0080));
    let Place::Image(index) = symbols.place(text + 0x41) else {
        panic!("a runner function");
    };
    assert_eq!(symbols.name(index), "lx_cond");
    let Place::Image(index) = symbols.place(text + 0x2ff) else {
        panic!("main");
    };
    assert_eq!(symbols.name(index), "main");
    assert_eq!(
        symbols.place(text + 0x8),
        Place::Outside,
        "before the first function"
    );
    assert_eq!(symbols.place(text + 0x300), Place::Outside, "past the code");
    assert_eq!(symbols.place(BASE + u64::from(DATA) + 8), Place::Outside);
    assert_eq!(symbols.place(0x7ffd_0000_1000), Place::Outside);
}

#[test]
fn an_image_without_symbols_or_cut_short_is_refused() {
    let mut bytes = image();
    bytes[0x84 + 8..0x84 + 12].copy_from_slice(&0u32.to_le_bytes());
    let error = layout(&bytes[..0x400]).expect_err("no symbols");
    assert!(error.contains("PointerToSymbolTable is 0"), "{error}");
    let bytes = image();
    let layout = layout(&bytes[..0x400]).expect("layout");
    let error = Symbols::read(&layout, &bytes[0x400..0x410])
        .err()
        .expect("short");
    assert!(error.contains("past the file's end"), "{error}");
    let error = super::layout(&[0u8; 0x40]).expect_err("no PE");
    assert!(
        error.contains("e_lfanew") || error.contains("PE signature"),
        "{error}"
    );
}

/// Opt-in: `PSXRS_SAMPLE_IMAGE=<lift-image.exe>` and `PSXRS_SAMPLE_EXPECT=<hex host>=<f_ name>`
/// (one pair, as `llvm-nm` prints it) check a real image.
#[test]
fn a_real_image_maps_like_its_symbol_listing() {
    let (Some(image), Some(expect)) = (
        std::env::var_os("PSXRS_SAMPLE_IMAGE"),
        std::env::var("PSXRS_SAMPLE_EXPECT").ok(),
    ) else {
        return;
    };
    let symbols = super::super::read_symbols(std::path::Path::new(&image)).expect("symbols");
    let (host, name) = expect.split_once('=').expect("host=name");
    let host = u64::from_str_radix(host, 16).expect("hex");
    let guest = u64::from_str_radix(name.trim_start_matches("f_"), 16).expect("guest");
    assert_eq!(symbols.place(host), Place::Lifted(guest));
    assert_eq!(symbols.place(host + 1), Place::Lifted(guest));
}
