//! The opt-in real-dump verification (docs/00 §5): point `PSXRS_DUMP_PS4` at the owner's Senran
//! Kagura package and run `cargo test -p package --release -- --ignored`. Without the
//! variable the test reports and passes; with it every deliverable line is asserted.

use std::path::Path;

use package::constants;
use package::services::Pkg4;

fn dump() -> Option<String> {
    std::env::var("PSXRS_DUMP_PS4")
        .ok()
        .filter(|value| !value.is_empty())
}

#[test]
fn the_real_fake_package_probes_lists_and_reads() {
    let Some(path) = dump() else {
        println!("skipped: set PSXRS_DUMP_PS4 to the owner's .pkg to run this");
        return;
    };

    let package = Pkg4::open(Path::new(&path)).expect("the package opens");

    let game = package.game();
    assert_eq!(game.console, package::Console::Ps4);
    assert_eq!(game.title_id, "CUSA03235");
    assert_eq!(game.title, "SENRAN KAGURA ESTIVAL VERSUS");
    assert_eq!(game.content_id, "UP1023-CUSA03235_00-0000000000000000");
    assert!(!game.version.is_empty(), "param.sfo APP_VER is present");
    assert!(!game.icon_png.is_empty(), "icon0.png is present");
    assert!(
        game.icon_png.starts_with(&[0x89, b'P', b'N', b'G']),
        "the icon is a PNG"
    );

    let paths: Vec<&str> = package.files().iter().map(|f| f.path.as_str()).collect();
    assert!(
        paths.contains(&"eboot.bin"),
        "eboot.bin is listed; got {paths:?}"
    );
    // This dump keeps param.sfo and icon0.png as CNT entries (read for the probe above), not in
    // the inner tree; its sce_sys holds keystone and the about sprx. Recorded as seen.
    assert!(
        paths.iter().any(|p| p.contains("sce_sys/keystone")),
        "sce_sys/keystone is listed; got {paths:?}"
    );
    assert!(
        paths.iter().any(|p| p.starts_with("sce_module/")),
        "sce_module prxs are listed; got {paths:?}"
    );
    assert!(
        paths.len() > 150,
        "the tree is fully listed: {}",
        paths.len()
    );
    println!("listed {} inner files", paths.len());
    for path in &paths {
        println!("  {path}");
    }

    let eboot = package.read("eboot.bin").expect("eboot.bin reads");
    assert_eq!(
        &eboot[0..4],
        &constants::SELF_MAGIC_PS4,
        "eboot.bin starts with the PS4 SELF magic"
    );
    println!("eboot.bin: {} bytes, SELF magic ok", eboot.len());

    let libc = package.read("sce_module/libc.prx").expect("libc.prx reads");
    assert_eq!(
        &libc[0..4],
        &constants::SELF_MAGIC_PS4,
        "sce_module prxs are SELF containers too"
    );
}

/// Positioned reads equal the whole-file read: odd-sized steps across block borders, a jump
/// back, the tail and past the end. The metadata entries read plain.
#[test]
fn the_real_package_reads_by_range_what_it_reads_whole() {
    let Some(path) = dump() else {
        println!("skipped: set PSXRS_DUMP_PS4 to the owner's .pkg to run this");
        return;
    };
    let package = std::sync::Arc::new(Pkg4::open(Path::new(&path)).expect("the package opens"));
    let whole = package.read("eboot.bin").expect("eboot.bin reads");
    let mut reader = package::services::Pkg4Reader::open(&package, "eboot.bin")
        .expect("opens")
        .expect("eboot.bin is in the tree");
    assert_eq!(reader.size(), whole.len() as u64);
    let mut joined = Vec::new();
    let mut chunk = vec![0u8; 100_003];
    loop {
        let count = reader
            .read_at(joined.len() as u64, &mut chunk)
            .expect("range");
        if count == 0 {
            break;
        }
        joined.extend_from_slice(&chunk[..count]);
    }
    assert!(joined == whole, "ranges join to the whole file");
    let mut early = [0u8; 4];
    assert_eq!(reader.read_at(0, &mut early).expect("jump back"), 4);
    assert_eq!(early, constants::SELF_MAGIC_PS4);
    let tail = whole.len() as u64 - 3;
    assert_eq!(reader.read_at(tail, &mut chunk).expect("tail"), 3);
    assert_eq!(chunk[..3], whole[whole.len() - 3..]);
    assert_eq!(
        reader.read_at(whole.len() as u64, &mut chunk).expect("end"),
        0
    );
    assert!(
        package::services::Pkg4Reader::open(&package, "no/such/file")
            .expect("a missing file is not an error")
            .is_none()
    );

    let sfo = package
        .metadata(constants::ENTRY_ID_PARAM_SFO)
        .expect("param.sfo entry")
        .expect("param.sfo is present");
    assert_eq!(sfo[..4], constants::PSF_MAGIC);
    assert!(package.metadata(0x7fff_0000).expect("no entry").is_none());
}
