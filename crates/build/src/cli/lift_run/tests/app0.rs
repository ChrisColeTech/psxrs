#![allow(clippy::expect_used)]

use std::path::{Path, PathBuf};

use super::{App0, root, vfs};

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("psxrs-app0-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(path.join("sce_sys")).expect("sce_sys");
    std::fs::write(
        path.join("sce_sys/param.json"),
        br#"{"titleId":"PPSA00001","contentId":"EP0000-PPSA00001_00-FIXTURE000000000","contentVersion":"01.000.000","localizedParameters":{"defaultLanguage":"en-US","en-US":{"titleName":"Fixture"}}}"#,
    )
    .expect("param");
    std::fs::write(path.join("sce_sys/icon0.png"), b"png").expect("icon");
    path
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
    std::fs::write(path, bytes).expect("write");
}

/// A build that recorded no source serves no `/app0`.
#[test]
fn no_source_serves_nothing() {
    assert_eq!(root(""), Ok(None));
}

/// A plain folder (its executable at the root) serves `/app0` from the folder itself.
#[test]
fn a_plain_folder_is_its_own_app0() {
    let path = folder("plain");
    write(&path.join("eboot.bin"), b"self");
    let app0 = root(&path.to_string_lossy())
        .expect("probes")
        .expect("served");
    assert_eq!(app0, App0::Folders(vec![path.clone()]));
    // The VFS over it serves the folder's own files.
    let served = vfs(&app0).expect("vfs");
    assert_eq!(
        served.host_path("/app0/eboot.bin").expect("host path"),
        path.join("eboot.bin")
    );
    assert!(matches!(
        served.node("/app0/eboot.bin"),
        Ok(Some(os::Node::File { size: 4, .. }))
    ));
    std::fs::remove_dir_all(path).expect("remove");
}

/// A patch over its application serves `/app0` from both host folders: the upper layer's file
/// wins by path, and a file only the lower layer has shows through (docs/13 §6.3).
#[test]
fn layered_folders_serve_the_upper_first_and_show_the_lower() {
    let upper = folder("layer-upper");
    let lower = folder("layer-lower");
    write(&upper.join("eboot.bin"), b"patched");
    write(&upper.join("patched-only.dat"), b"one");
    write(&lower.join("eboot.bin"), b"base");
    write(&lower.join("base-only.dat"), b"two");
    let app0 = App0::Folders(vec![upper.clone(), lower.clone()]);
    let served = vfs(&app0).expect("vfs");
    let bytes = |guest: &str| {
        let mut file = served.open(guest).expect("open").expect("file");
        let mut out = Vec::new();
        let mut buffer = [0u8; 16];
        loop {
            let got = file.read_at(out.len() as u64, &mut buffer).expect("read");
            if got == 0 {
                break;
            }
            out.extend_from_slice(&buffer[..got]);
        }
        out
    };
    assert_eq!(
        bytes("/app0/eboot.bin"),
        b"patched",
        "the upper layer's file wins"
    );
    assert_eq!(
        bytes("/app0/base-only.dat"),
        b"two",
        "the lower shows through"
    );
    assert_eq!(bytes("/app0/patched-only.dat"), b"one");
    assert_eq!(served.node("/app0/absent.dat").expect("node"), None);
    std::fs::remove_dir_all(upper).expect("remove");
    std::fs::remove_dir_all(lower).expect("remove");
}

/// A dump tool's layout (`app0`, `source`, `sce_sys`) serves its `app0` folder, and below it
/// the dump's own `sce_sys` files `app0` lacks (GTA VI's trophy package), nothing else.
#[test]
fn a_dumped_folder_serves_its_app0_then_its_metadata() {
    let path = folder("dumped");
    write(&path.join("app0/sce_sys/param.json"), b"app0's");
    std::fs::create_dir_all(path.join("app0/sce_sys/trophy2")).expect("empty trophy2");
    write(&path.join("sce_sys/trophy2/trophy00.ucp"), b"ucp");
    write(&path.join("source/eboot.bin"), b"self");
    let app0 = root(&path.to_string_lossy())
        .expect("probes")
        .expect("served");
    assert_eq!(app0, App0::Dumped(vec![path.clone()]));
    let served = vfs(&app0).expect("vfs");
    let size = |guest: &str| match served.node(guest).expect("node") {
        Some(os::Node::File { size, .. }) => Some(size),
        _ => None,
    };
    assert_eq!(
        size("/app0/sce_sys/param.json"),
        Some(6),
        "app0's own file first"
    );
    assert_eq!(
        size("/app0/sce_sys/trophy2/trophy00.ucp"),
        Some(3),
        "the dump's below"
    );
    assert_eq!(size("/app0/sce_sys/icon0.png"), Some(3));
    assert_eq!(
        size("/app0/source/eboot.bin"),
        None,
        "nothing outside sce_sys"
    );
    assert_eq!(
        served
            .host_path("/app0/sce_sys/param.json")
            .expect("host path"),
        path.join("app0/sce_sys/param.json")
    );
    std::fs::remove_dir_all(path).expect("remove");
}

/// A source that is no longer readable as a game fails, naming why.
#[test]
fn an_unreadable_source_fails() {
    let path = folder("unreadable");
    let file = path.join("not-a-package.bin");
    write(&file, b"junk");
    assert!(root(&file.to_string_lossy()).is_err());
    std::fs::remove_dir_all(path).expect("remove");
}

/// The owner's real patch package (`PSXRS_DUMP_PS4_PATCH`, its application beside it) serves
/// `/app0` from both packages: the patch's files first, the application's under them, and the
/// metadata entries under `sce_sys`.
#[test]
fn a_real_patch_package_serves_app0_over_its_application() {
    let Some(source) = std::env::var_os("PSXRS_DUMP_PS4_PATCH").filter(|value| !value.is_empty())
    else {
        println!("skipped: set PSXRS_DUMP_PS4_PATCH to a patch .pkg beside its application");
        return;
    };
    let app0 = root(&source.to_string_lossy())
        .expect("probes")
        .expect("served");
    let App0::Packages(layers) = &app0 else {
        panic!("a package source is served from packages: {app0:?}");
    };
    assert_eq!(layers.len(), 2);
    let served = vfs(&app0).expect("both packages open");
    let size = |vfs: &os::Vfs, path: &str| match vfs.node(path).expect("node") {
        Some(os::Node::File { size, .. }) => Some(size),
        _ => None,
    };
    let alone = |layer: &std::path::Path| {
        os::Vfs::mounted(std::sync::Arc::new(
            os::PackageMount::open(layer).expect("layer opens"),
        ))
    };
    let (upper, lower) = (alone(&layers[0]), alone(&layers[1]));
    // The patch's eboot wins; the application's module shows through.
    let (eboot, module) = ("/app0/eboot.bin", "/app0/sce_module/libc.prx");
    assert!(size(&served, eboot).is_some());
    assert_eq!(size(&served, eboot), size(&upper, eboot));
    assert_ne!(size(&upper, eboot), size(&lower, eboot));
    assert_eq!(size(&upper, module), None);
    assert!(size(&lower, module).is_some());
    assert_eq!(size(&served, module), size(&lower, module));
    assert!(matches!(
        served.node("/app0/sce_module"),
        Ok(Some(os::Node::Directory { .. }))
    ));
    assert!(served.node("/app0/no/such/file").expect("node").is_none());
    let mut file = served
        .open("/app0/sce_sys/param.sfo")
        .expect("open")
        .expect("metadata");
    let mut magic = [0u8; 4];
    assert_eq!(file.read_at(0, &mut magic), Ok(4));
    assert_eq!(magic, package::constants::PSF_MAGIC);
    let mut module = served
        .open("/app0/sce_module/libc.prx")
        .expect("open")
        .expect("file");
    assert_eq!(module.read_at(0, &mut magic), Ok(4));
    assert_eq!(magic, package::constants::SELF_MAGIC_PS4);
}
