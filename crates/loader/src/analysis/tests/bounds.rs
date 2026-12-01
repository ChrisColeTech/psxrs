use std::time::{Duration, Instant};

use super::*;
use crate::model::{Fde, Symbol};

const BASE: u64 = 0x1000;

/// A one-segment executable ELF of `size` code bytes at `BASE`.
fn image(size: usize) -> ElfImage {
    let mut data = vec![0u8; 0x200 + size];
    data[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    data[0x10..0x12].copy_from_slice(&0xfe10u16.to_le_bytes());
    data[0x12..0x14].copy_from_slice(&62u16.to_le_bytes());
    data[0x14..0x18].copy_from_slice(&1u32.to_le_bytes());
    data[0x18..0x20].copy_from_slice(&BASE.to_le_bytes());
    data[0x20..0x28].copy_from_slice(&0x40u64.to_le_bytes());
    data[0x34..0x36].copy_from_slice(&64u16.to_le_bytes());
    data[0x36..0x38].copy_from_slice(&56u16.to_le_bytes());
    data[0x38..0x3a].copy_from_slice(&1u16.to_le_bytes());
    data[0x40..0x44].copy_from_slice(&1u32.to_le_bytes());
    data[0x44..0x48].copy_from_slice(&5u32.to_le_bytes());
    data[0x48..0x50].copy_from_slice(&0x200u64.to_le_bytes());
    data[0x50..0x58].copy_from_slice(&BASE.to_le_bytes());
    data[0x60..0x68].copy_from_slice(&(size as u64).to_le_bytes());
    data[0x68..0x70].copy_from_slice(&(size as u64).to_le_bytes());
    data[0x70..0x78].copy_from_slice(&0x10u64.to_le_bytes());
    crate::formats::parse("fixture.elf", &data).unwrap()
}

fn fde(start: u64, size: u64) -> Fde {
    Fde {
        address: 0,
        cie: 0,
        start,
        size,
        lsda_address: None,
        lsda: None,
    }
}

fn function(value: u64, size: u64) -> Symbol {
    Symbol {
        name: String::new(),
        value,
        size,
        binding: 1,
        kind: STT_FUNC,
        section: 1,
    }
}

/// The definition the index must reproduce: a scan of every record per query.
fn scanned(image: &ElfImage) -> Vec<(u64, u64)> {
    let fdes = image
        .fdes
        .iter()
        .filter(|fde| fde.size > 0)
        .map(|fde| (fde.start, fde.start + fde.size));
    let symbols = image
        .dynamic
        .symbols
        .iter()
        .filter(|symbol| symbol.size > 0 && symbol.kind == STT_FUNC && symbol.section != SHN_UNDEF)
        .map(|symbol| (symbol.value, symbol.value + symbol.size));
    fdes.chain(symbols).collect()
}

#[test]
fn the_index_answers_as_a_scan_of_every_record_does() {
    let mut image = image(0x400);
    // Overlapping, nested, repeated-start and empty records, and an undefined symbol.
    image.fdes = vec![
        fde(BASE, 0x40),
        fde(BASE + 0x10, 0x10),
        fde(BASE + 0x80, 0x20),
        fde(BASE + 0x80, 0x30),
        fde(BASE + 0x100, 0),
    ];
    image.dynamic.symbols = vec![
        function(BASE + 0x8, 0x100),
        function(BASE + 0x80, 0x10),
        function(BASE + 0x200, 0x10),
        Symbol {
            section: SHN_UNDEF,
            ..function(BASE + 0x300, 0x40)
        },
    ];
    let records = scanned(&image);
    let strong: BTreeSet<u64> = [BASE, BASE + 0x150, BASE + 0x200, BASE + 0x310].into();
    let extents = Extents::new(&image);
    for address in BASE..BASE + 0x400 {
        let exact = records
            .iter()
            .filter(|(start, _)| *start == address)
            .map(|(_, end)| *end)
            .max();
        assert_eq!(extents.metadata_end(address), exact, "{address:#x}");
        let enclosing = records
            .iter()
            .filter(|(start, end)| *start <= address && address < *end)
            .map(|(_, end)| *end)
            .min();
        assert_eq!(extents.enclosing_end(address), enclosing, "{address:#x}");
        let expected = enclosing.unwrap_or_else(|| next_end(&image, &strong, address));
        assert_eq!(demand_end(&image, address, &strong), expected);
    }
    let bounds = function_bounds(&image, &strong);
    assert_eq!(bounds[&BASE], BASE + 0x40);
    // No record starts at 0x150: the next root bounds it; the last runs to the segment's end.
    assert_eq!(bounds[&(BASE + 0x150)], BASE + 0x200);
    assert_eq!(bounds[&(BASE + 0x200)], BASE + 0x210);
    assert_eq!(bounds[&(BASE + 0x310)], BASE + 0x400);
}

/// 150,000 records and as many roots (half a PS5 open-world eboot): a scan of every record per
/// root is 2 x 10^10 steps, minutes even optimized; the index takes well under a second.
#[test]
fn bounds_of_a_large_image_do_not_scan_every_record_per_root() {
    const COUNT: u64 = 150_000;
    let mut image = image((COUNT * 16) as usize);
    image.fdes = (0..COUNT).map(|n| fde(BASE + n * 16, 12)).collect();
    let roots: BTreeSet<u64> = (0..COUNT).map(|n| BASE + n * 16).collect();
    let started = Instant::now();
    let bounds = function_bounds(&image, &roots);
    let extents = Extents::new(&image);
    let ends: u64 = roots
        .iter()
        .map(|root| extents.demand_end(&image, root + 4, &roots) - root)
        .sum();
    let elapsed = started.elapsed();
    assert_eq!(bounds.len() as u64, COUNT);
    assert!(bounds.iter().all(|(root, end)| *end == root + 12));
    assert_eq!(ends, COUNT * 12);
    assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");
}
