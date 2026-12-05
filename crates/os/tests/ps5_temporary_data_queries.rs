#![allow(clippy::expect_used)]

//! `sceAppContentTemporaryDataMount2`: the checks, the mount point written, FORMAT emptying the
//! folder behind `/temp0`, and BUSY for a second mount.

#[allow(dead_code)]
#[path = "support/ampr_title.rs"]
mod ampr_title;

const LIBRARY: &str = "libSceAppContent";
const MOUNT2: &str = "buYbeLOGWmA";
const PARAMETER: u64 = 0x80d9_0002;
const BUSY: u64 = 0x80d9_0003;
const OUT: u64 = 0x1100;

#[test]
fn a_formatted_mount_empties_temp0_and_names_it() {
    let test = "temp-format";
    let title = ampr_title::title(test);
    let folder = ampr_title::temporary_root(test);
    std::fs::create_dir_all(folder.join("cache/deep")).expect("folders");
    std::fs::write(folder.join("cache/deep/a.bin"), b"a").expect("file");
    std::fs::write(folder.join("b.bin"), b"b").expect("file");
    title.put(OUT, &[0xa5; 16]);
    assert_eq!(title.call(LIBRARY, MOUNT2, &[1, 0]), PARAMETER, "no output");
    assert_eq!(
        title.call(LIBRARY, MOUNT2, &[2, OUT]),
        PARAMETER,
        "option 2"
    );
    assert_eq!(
        title.get::<16>(OUT),
        [0xa5; 16],
        "nothing written on a refusal"
    );
    assert_eq!(title.call(LIBRARY, MOUNT2, &[1, OUT]), 0);
    let mut name = [0u8; 16];
    name[..6].copy_from_slice(b"/temp0");
    assert_eq!(title.get::<16>(OUT), name);
    let left: Vec<_> = std::fs::read_dir(&folder).expect("folder").collect();
    assert!(left.is_empty(), "FORMAT leaves nothing: {left:?}");
    assert!(folder.is_dir(), "the folder itself stays");
    assert_eq!(title.call(LIBRARY, MOUNT2, &[0, OUT]), BUSY);
}

#[test]
fn a_plain_mount_keeps_what_is_there() {
    let test = "temp-keep";
    let title = ampr_title::title(test);
    let folder = ampr_title::temporary_root(test);
    std::fs::write(folder.join("kept.bin"), b"k").expect("file");
    assert_eq!(title.call(LIBRARY, MOUNT2, &[0, OUT]), 0);
    assert!(folder.join("kept.bin").is_file());
}
