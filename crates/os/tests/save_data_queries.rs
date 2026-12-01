//! `libSceSaveData` over a temporary host folder, with the file calls writing into the mounted
//! directory: what a title does to save and load. Codes and layouts are the reference's
//! (docs/waves/X8.md).
#![allow(clippy::expect_used)]

mod save_data_fixture;
mod support;

use save_data_fixture::{
    BASE, DATA, Fixture, KERNEL, NAME, PARAM, PATH, RDWR_CREATE2, RESULT, SAVE, USER,
};

#[test]
fn a_title_saves_unmounts_and_loads_its_file_back() {
    let fixture = Fixture::new("roundtrip");
    assert_eq!(
        fixture.mount("SLOT0", RDWR_CREATE2),
        0x809f_0001,
        "not initialised"
    );
    assert_eq!(fixture.call(SAVE, "ZkZhskCPXFw", vec![]), 0);
    assert_eq!(fixture.mount("SLOT0", 0x2), 0x809f_0008, "nothing to mount");
    assert_eq!(fixture.mount("../x", RDWR_CREATE2), 0x809f_0000);
    assert_eq!(fixture.mount("SLOT0", RDWR_CREATE2), 0);
    assert_eq!(&fixture.peek(RESULT, 11), b"/savedata0\0");
    assert_eq!(fixture.peek(RESULT + 28, 4), 1u32.to_le_bytes(), "created");
    assert_eq!(fixture.mount("SLOT0", RDWR_CREATE2), 0x809f_0003, "busy");

    // create, write, write at an offset, truncate, sync
    let file = fixture.open("/savedata0/game.dat", 0x602);
    assert_eq!(file, 3);
    fixture.poke(DATA, b"hello save data");
    assert_eq!(
        fixture.call(KERNEL, "4wSze92BhLI", vec![file, DATA, 15]),
        15
    );
    assert_eq!(
        fixture.call(KERNEL, "nKWi-N2HBV4", vec![file, DATA, 5, 6]),
        5
    );
    assert_eq!(fixture.call(KERNEL, "VW3TVZiM4-E", vec![file, 11]), 0);
    assert_eq!(fixture.call(KERNEL, "fTx66l5iWIA", vec![file]), 0);
    assert_eq!(fixture.call(KERNEL, "UK2Tl2DWUns", vec![file]), 0);
    let host = fixture.root.join("saves/10000000/CUSA00001/SLOT0");
    assert_eq!(
        std::fs::read(host.join("game.dat")).expect("host file"),
        b"hello hello"
    );
    assert!(host.join("sce_sys/param.sfo").is_file());

    // a read-only descriptor refuses writes; directories and renames
    let reader = fixture.open("/savedata0/game.dat", 0);
    assert_eq!(
        fixture.call(KERNEL, "4wSze92BhLI", vec![reader, DATA, 1]),
        0x8002_0009
    );
    assert_eq!(fixture.call(KERNEL, "UK2Tl2DWUns", vec![reader]), 0);
    fixture.text(PATH, "/savedata0/sub");
    assert_eq!(fixture.call(KERNEL, "1-LFLmRFxxM", vec![PATH, 0o777]), 0);
    assert_eq!(
        fixture.call(KERNEL, "1-LFLmRFxxM", vec![PATH, 0o777]),
        0x8002_0011
    );
    fixture.text(DATA, "/savedata0/sub/moved.dat");
    fixture.text(PATH, "/savedata0/game.dat");
    assert_eq!(fixture.call(KERNEL, "52NcYU9+lEo", vec![PATH, DATA]), 0);
    fixture.text(PATH, "/savedata0/sub");
    assert_eq!(
        fixture.call(KERNEL, "naInUjYt3so", vec![PATH]),
        0x8002_0042,
        "not empty"
    );
    assert_eq!(
        fixture.call(KERNEL, "AUXVxWeJU-A", vec![PATH]),
        0x8002_0001,
        "a directory"
    );
    fixture.text(PATH, "/app0/new.dat");
    assert_eq!(
        fixture.call(KERNEL, "1-LFLmRFxxM", vec![PATH, 0o777]),
        0x8002_001e
    );

    // unmount: the mount point is gone; mount again and read the bytes back
    fixture.text(NAME, "/savedata0");
    assert_eq!(
        fixture.call(SAVE, "yKDy8S5yLA0", vec![]),
        0x809f_0003,
        "terminate: busy"
    );
    assert_eq!(fixture.call(SAVE, "BMR4F-Uek3E", vec![NAME]), 0);
    assert_eq!(fixture.call(SAVE, "BMR4F-Uek3E", vec![NAME]), 0x809f_0008);
    assert_eq!(
        fixture.mount("SLOT0", 0x4),
        0x809f_0007,
        "create on an existing one"
    );
    assert_eq!(fixture.mount("SLOT0", 0x1), 0);
    assert_eq!(
        fixture.peek(RESULT + 28, 4),
        [0; 4],
        "not created this time"
    );
    let file = fixture.open("/savedata0/sub/moved.dat", 0);
    assert_eq!(
        fixture.call(KERNEL, "Cg4srZ6TKbU", vec![file, DATA, 64]),
        11
    );
    assert_eq!(&fixture.peek(DATA, 11), b"hello hello");
    assert_eq!(
        fixture.open("/savedata0/x.dat", 0x602),
        0x8002_001e,
        "read-only mount"
    );
}

#[test]
fn parameters_icons_search_and_delete() {
    let fixture = Fixture::new("params");
    assert_eq!(fixture.call(SAVE, "ZkZhskCPXFw", vec![]), 0);
    for directory in ["AUTO", "SLOT1", "SLOT2"] {
        assert_eq!(fixture.mount(directory, RDWR_CREATE2), 0);
    }
    assert_eq!(&fixture.peek(RESULT, 11), b"/savedata2\0");
    let point = RESULT;
    // title alone, then the user parameter, then everything read back
    fixture.text(DATA, "Chapter 3");
    assert_eq!(
        fixture.call(SAVE, "85zul--eGXs", vec![point, 1, DATA, 10]),
        0
    );
    fixture.poke(DATA, &7u32.to_le_bytes());
    assert_eq!(
        fixture.call(SAVE, "85zul--eGXs", vec![point, 4, DATA, 4]),
        0
    );
    assert_eq!(
        fixture.call(SAVE, "85zul--eGXs", vec![point, 5, DATA, 4]),
        0x809f_0000
    );
    assert_eq!(
        fixture.call(SAVE, "XgvSuIdnMlw", vec![point, 0, PARAM, 1328, DATA]),
        0
    );
    assert_eq!(&fixture.peek(PARAM, 10), b"Chapter 3\0");
    assert_eq!(fixture.peek(PARAM + 1280, 4), 7u32.to_le_bytes());
    assert_eq!(fixture.peek(DATA, 8), 1328u64.to_le_bytes());
    assert_eq!(
        fixture.call(SAVE, "XgvSuIdnMlw", vec![point, 1, PARAM, 5, DATA]),
        0
    );
    assert_eq!(&fixture.peek(PARAM, 5), b"Chap\0", "cut to the buffer");
    assert_eq!(fixture.peek(DATA, 8), 5u64.to_le_bytes());

    // icon: saved, then loaded into a smaller buffer with the real size reported
    let icon = BASE + 0x800;
    fixture.poke(DATA, b"PNGDATA!");
    for (at, value) in [(0, DATA), (8, 8), (16, 8)] {
        fixture.poke(icon + at, &value.to_le_bytes());
    }
    assert_eq!(fixture.call(SAVE, "c88Yy54Mx0w", vec![point, icon]), 0);
    for (at, value) in [(0, PARAM), (8, 4), (16, 0)] {
        fixture.poke(icon + at, &value.to_le_bytes());
    }
    assert_eq!(fixture.call(SAVE, "cGjO3wM3V28", vec![point, icon]), 0);
    assert_eq!(&fixture.peek(PARAM, 4), b"PNGD");
    assert_eq!(fixture.peek(icon + 16, 8), 8u64.to_le_bytes());
    let mut info = [0u64; 2];
    assert_eq!(fixture.call(SAVE, "65VH0Qaaz6s", vec![point, DATA]), 0);
    for (index, value) in info.iter_mut().enumerate() {
        let bytes = fixture.peek(DATA + index as u64 * 8, 8);
        *value = u64::from_le_bytes(bytes.try_into().expect("u64"));
    }
    assert_eq!(info, [96, 96], "96 blocks, nothing near a block used");

    // search "slot%" descending by name: two hits, one name slot
    let (condition, names) = (BASE + 0x900, BASE + 0xa00);
    fixture.text(NAME, "slot%");
    for (at, value) in [(0, USER), (8, 0), (16, NAME), (24, 1u64 << 32)] {
        fixture.poke(condition + at, &value.to_le_bytes());
    }
    for (at, value) in [(0, 0), (8, names), (16, 1), (24, 0), (32, 0)] {
        fixture.poke(RESULT + 0x40 + at, &value.to_le_bytes());
    }
    assert_eq!(
        fixture.call(SAVE, "dyIhnXq-0SM", vec![condition, RESULT + 0x40]),
        0
    );
    assert_eq!(fixture.peek(RESULT + 0x40, 4), 2u32.to_le_bytes(), "hits");
    assert_eq!(
        fixture.peek(RESULT + 0x40 + 20, 4),
        1u32.to_le_bytes(),
        "written"
    );
    assert_eq!(&fixture.peek(names, 6), b"SLOT2\0");

    // delete: refused while mounted, then gone from the host and from the search
    let request = BASE + 0xb00;
    fixture.text(NAME, "SLOT1");
    fixture.poke(request, &USER.to_le_bytes());
    fixture.poke(request + 16, &NAME.to_le_bytes());
    assert_eq!(
        fixture.call(SAVE, "S1GkePI17zQ", vec![request]),
        0x809f_0003
    );
    fixture.text(DATA, "/savedata1");
    assert_eq!(fixture.call(SAVE, "BMR4F-Uek3E", vec![DATA]), 0);
    assert_eq!(fixture.call(SAVE, "S1GkePI17zQ", vec![request]), 0);
    assert!(!fixture.root.join("saves/10000000/CUSA00001/SLOT1").exists());
}
