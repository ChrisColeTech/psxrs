use super::*;
use crate::model::{Cie, DynamicInfo, Lsda, Segment};

const CODE: u64 = 0x1000;
const FRAME: u64 = 0x3000;

/// A record at `address` for `[start, start + size)`, with an LSDA.
fn fde(address: u64, start: u64, size: u64) -> Fde {
    Fde {
        address,
        cie: 0,
        start,
        size,
        lsda_address: Some(0x5000),
        lsda: Some(Lsda {
            address: 0x5000,
            landing_pad_base: start,
            call_sites: Vec::new(),
            actions: Vec::new(),
            types: Vec::new(),
        }),
    }
}

/// Code and unwind data in one executable segment, as in Neptunia x SK; starts are relative to
/// their own field.
fn image(fdes: Vec<Fde>) -> ElfImage {
    ElfImage {
        file: "records.elf".to_owned(),
        elf_type: 0xfe00,
        entry: CODE,
        segments: vec![Segment {
            kind: 1,
            flags: 5,
            offset: 0,
            address: CODE,
            file_size: 0x4000,
            memory_size: 0x4000,
            alignment: 0x1000,
        }],
        dynamic: DynamicInfo::default(),
        eh_frame_roots: Vec::new(),
        cies: vec![Cie {
            address: FRAME,
            augmentation: "zPLR".to_owned(),
            code_alignment: 1,
            data_alignment: -8,
            return_register: 16,
            fde_encoding: DW_EH_PE_PCREL | 0x0b,
            lsda_encoding: Some(DW_EH_PE_PCREL | 0x0b),
            personality: None,
        }],
        fdes,
    }
}

/// The records kept, by address, and the counts.
fn kept(fdes: Vec<Fde>, table: &[(u64, u64)]) -> (Vec<u64>, FdeSigns) {
    let mut image = image(fdes);
    let signs = keep_functions(&mut image, table, 0);
    (image.fdes.iter().map(|fde| fde.address).collect(), signs)
}

#[test]
fn a_removed_function_s_record_has_both_signs_and_is_dropped() {
    let removed = fde(FRAME + 0x40, FRAME + 0x48, 0x200);
    let fdes = vec![fde(FRAME + 0x20, CODE, 0x10), removed];
    let (records, signs) = kept(fdes, &[(CODE, FRAME + 0x20)]);
    assert_eq!(records, [FRAME + 0x20]);
    let expected = FdeSigns {
        records: 2,
        header_usable: true,
        zero_and_unlisted: 1,
        removed_lsdas: 1,
        ..FdeSigns::default()
    };
    assert_eq!(signs, expected);
}

#[test]
fn a_usable_table_decides_when_the_signs_disagree() {
    // Not listed, with a start that is not 0; and listed, with a start of 0.
    let zero = FRAME + 0x48;
    let fdes = vec![
        fde(FRAME + 0x20, CODE, 0x10),
        fde(FRAME + 0x40, zero, 0x10),
        fde(FRAME + 0x60, CODE + 0x10, 0x10),
    ];
    let table = [(CODE, FRAME + 0x20), (zero, FRAME + 0x40)];
    let (records, signs) = kept(fdes, &table);
    assert_eq!(records, [FRAME + 0x20, FRAME + 0x40]);
    assert!(signs.header_usable);
    assert_eq!((signs.zero_only, signs.unlisted_only), (1, 1));
}

#[test]
fn a_bad_table_is_not_used_and_a_start_of_zero_decides() {
    let (first, second) = (FRAME + 0x20, FRAME + 0x60);
    let fdes = || {
        let removed = fde(FRAME + 0x40, FRAME + 0x48, 0x10);
        let real = fde(second, CODE + 0x10, 0x10);
        vec![fde(first, CODE, 0x10), removed, real]
    };
    let tables: [&[(u64, u64)]; 5] = [
        &[],
        // Out of order; a start the record does not have; no record there; outside the code.
        &[(CODE + 0x10, second), (CODE, first)],
        &[(CODE + 1, first)],
        &[(CODE, first + 4)],
        &[(0x10, first)],
    ];
    for table in tables {
        let (records, signs) = kept(fdes(), table);
        assert!(!signs.header_usable, "{table:x?}");
        assert_eq!(records, [first, second], "{table:x?}");
    }
}

#[test]
fn a_record_must_be_inside_executable_memory_as_a_whole() {
    let end = CODE + 0x4000;
    let fdes = vec![fde(FRAME + 0x20, end - 8, 8), fde(FRAME + 0x40, end - 4, 8)];
    let table = [(end - 8, FRAME + 0x20), (end - 4, FRAME + 0x40)];
    let (records, signs) = kept(fdes, &table);
    assert_eq!(records, [FRAME + 0x20]);
    assert_eq!((signs.header_usable, signs.outside_code), (true, 1));
}
