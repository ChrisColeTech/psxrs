//! The opt-in real-dump verification (docs/00 §5): point `PSXRS_DUMP_PS4` at the owner's Senran
//! Kagura package and run `cargo test -p psxrs-package --release -- --ignored`. Without the
//! variable the test reports and passes; with it every deliverable line is asserted.

use std::path::Path;

use psxrs_package::constants;
use psxrs_package::services::Pkg4;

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
    assert_eq!(game.console, psxrs_package::Console::Ps4);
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
