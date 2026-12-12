use std::borrow::Cow;

use super::{name_of, swapped_in};

fn folder(label: &str) -> std::path::PathBuf {
    let folder =
        std::env::temp_dir().join(format!("psxrs-wave-swap-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

#[test]
fn a_module_is_written_once_and_kept_when_nothing_replaces_it() {
    let folder = folder("kept");
    let words = [0x0723_0203, 1, 2, 3];
    let name = name_of(&words);
    assert_eq!(name.len(), 16);
    assert!(matches!(swapped_in(&folder, &words), Cow::Borrowed(_)));
    let written = std::fs::read(folder.join(format!("{name}.spv"))).expect("written");
    assert_eq!(written.len(), 16);
    assert_eq!(written[..4], 0x0723_0203u32.to_le_bytes());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_replacement_beside_it_is_compiled_in_its_place() {
    let folder = folder("replaced");
    let words = [0x0723_0203, 1, 2, 3];
    let name = name_of(&words);
    std::fs::create_dir_all(&folder).expect("folder");
    let new: Vec<u8> = [0x0723_0203u32, 9, 8]
        .iter()
        .flat_map(|it| it.to_le_bytes())
        .collect();
    std::fs::write(folder.join(format!("{name}.new.spv")), &new).expect("write");
    assert_eq!(swapped_in(&folder, &words).as_ref(), [0x0723_0203, 9, 8]);
    // Bytes that are not whole words are refused, and the module's own are used.
    std::fs::write(folder.join(format!("{name}.new.spv")), &new[..7]).expect("write");
    assert_eq!(swapped_in(&folder, &words).as_ref(), words);
    let _ = std::fs::remove_dir_all(&folder);
}
