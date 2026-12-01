//! Landing pads are decoded as blocks of the strong analysis (nothing jumps to them), but only
//! when their whole LSDA can be believed.

use std::collections::BTreeMap;

use loader::analysis::{cfg, exceptions};
use loader::model::{CallSite, DynamicInfo, ElfImage, Fde, Lsda, Segment};

const START: u64 = 0x1000;
/// `ret`, then a pad the `ret` never runs into: `nop; call +0; ret`.
const CODE: [u8; 8] = [0xc3, 0x90, 0xe8, 0, 0, 0, 0, 0xc3];

fn site(landing_pad: Option<u64>) -> CallSite {
    CallSite {
        start: START,
        length: 1,
        landing_pad,
        action: None,
    }
}

/// One function over `size` bytes whose call sites have these pads.
fn image(size: u64, pads: &[Option<u64>]) -> ElfImage {
    let lsda = Lsda {
        address: 0x3000,
        landing_pad_base: START,
        call_sites: pads.iter().copied().map(site).collect(),
        actions: Vec::new(),
        types: Vec::new(),
    };
    ElfImage {
        file: "pads.elf".to_owned(),
        elf_type: 0xfe00,
        entry: START,
        segments: vec![Segment {
            kind: 1,
            flags: 5,
            offset: 0,
            address: START,
            file_size: CODE.len() as u64,
            memory_size: CODE.len() as u64,
            alignment: 0x1000,
        }],
        dynamic: DynamicInfo::default(),
        eh_frame_roots: vec![START],
        cies: Vec::new(),
        fdes: vec![Fde {
            address: 0x2000,
            cie: 0,
            start: START,
            size,
            lsda_address: Some(0x3000),
            lsda: Some(lsda),
        }],
    }
}

#[test]
fn the_strong_analysis_decodes_a_landing_pad_as_a_block() {
    let image = image(CODE.len() as u64, &[None, Some(START + 1)]);
    let found = exceptions::landing_pads(&image);
    assert_eq!(found.pads.into_iter().collect::<Vec<_>>(), [START + 1]);
    assert!(found.rejected.is_empty());
    let strong = cfg::analyze_strong(&image, &CODE, &[START]).expect("analysis");
    // The code ends where it did without the pad: data after it is not taken for code.
    assert_eq!(strong.code_end, Some(START + 1));
    let decoded: BTreeMap<u64, usize> = [(0, 1), (1, 1), (2, 5), (7, 1)]
        .map(|(at, size)| (START + at, size))
        .into();
    assert_eq!(strong.code_extents, decoded);
    // The pad is not a function. (The call in it is to 0x1007, which is.)
    assert!(!strong.functions.contains(&(START + 1)));
    // The conservative census and one function's analysis are as before.
    let census = cfg::analyze(&image, &CODE, &[START]).expect("census");
    assert_eq!(census.code_extents.len(), 1);
    let function = cfg::analyze_function(&image, &CODE, START).expect("function");
    assert_eq!(function.code_extents.len(), 1);
}

#[test]
fn one_bad_pad_rejects_its_whole_lsda() {
    let size = CODE.len() as u64;
    // Past the function's own range; before it; and past the executable bytes.
    for (size, bad) in [(2, START + 2), (size, START - 1), (0x100, START + 0x80)] {
        let image = image(size, &[Some(START + 1), Some(bad)]);
        let found = exceptions::landing_pads(&image);
        assert!(found.pads.is_empty(), "{bad:x}");
        assert_eq!(found.rejected, [START], "{bad:x}");
        let strong = cfg::analyze_strong(&image, &CODE, &[START]).expect("analysis");
        assert_eq!(strong.code_extents.len(), 1, "{bad:x}");
    }
}
