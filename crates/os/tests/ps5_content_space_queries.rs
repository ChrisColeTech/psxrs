#![allow(clippy::expect_used)]

//! `sceAppContentTemporaryDataGetAvailableSpaceKb` and `...DownloadDataGetAvailableSpaceKb`:
//! the argument and mount-point checks, `/temp0` only once mounted, the host volume's free
//! KiB, and `/download0`'s quota less what its files use.

#[allow(dead_code)]
#[path = "support/ampr_title.rs"]
mod ampr_title;

#[cfg(windows)]
use os::Store;

const LIBRARY: &str = "libSceAppContent";
#[cfg(windows)]
const MOUNT2: &str = "buYbeLOGWmA";
#[cfg(windows)]
const TEMPORARY: &str = "SaKib2Ug0yI";
const DOWNLOAD: &str = "Gl6w5i0JokY";
#[cfg(windows)]
const PARAMETER: u64 = 0x80d9_0002;
#[cfg(windows)]
const NOT_MOUNTED: u64 = 0x80d9_0004;
const POINT: u64 = 0x1100;
const KB: u64 = 0x1200;
const UNTOUCHED: [u8; 8] = [0xa5; 8];

fn point(name: &str) -> [u8; 16] {
    let mut bytes = [0u8; 16];
    bytes[..name.len()].copy_from_slice(name.as_bytes());
    bytes
}

/// The host volume's free KiB under `folder`, as the store reports it.
#[cfg(windows)]
fn host_kib(folder: std::path::PathBuf) -> u64 {
    os::HostStore::new(folder).free_bytes().expect("free") / 1024
}

// Windows-only until M2: the macOS host-service arm (docs/13 §4.1).
#[cfg(windows)]
#[test]
fn temporary_space_is_the_volume_free_kib_once_temp0_is_mounted() {
    let test = "space-temp";
    let title = ampr_title::title(test);
    title.put(KB, &UNTOUCHED);
    title.put(POINT, &point("/temp0"));
    assert_eq!(title.call(LIBRARY, TEMPORARY, &[0, KB]), PARAMETER);
    assert_eq!(title.call(LIBRARY, TEMPORARY, &[POINT, 0]), PARAMETER);
    assert_eq!(title.call(LIBRARY, TEMPORARY, &[POINT, KB]), NOT_MOUNTED);
    assert_eq!(
        title.get::<8>(KB),
        UNTOUCHED,
        "nothing written on a refusal"
    );
    assert_eq!(title.call(LIBRARY, MOUNT2, &[0, POINT]), 0);
    assert_eq!(title.call(LIBRARY, TEMPORARY, &[POINT, KB]), 0);
    let answered = u64::from_le_bytes(title.get::<8>(KB));
    let host = host_kib(ampr_title::temporary_root(test));
    assert!(answered > 0, "a volume with room");
    // The volume is shared with the rest of the machine: allow it 1 GiB of change.
    assert!(
        answered.abs_diff(host) < 1 << 20,
        "{answered} KiB, host {host} KiB"
    );
    title.put(POINT, &point("/temp1"));
    assert_eq!(title.call(LIBRARY, TEMPORARY, &[POINT, KB]), NOT_MOUNTED);
}

fn download_title(test: &str, quota_mib: u64) -> ampr_title::Title {
    let title = ampr_title::title(test);
    let download = ampr_title::download_root(test);
    let sce_sys = download.parent().expect("app0").join("sce_sys");
    std::fs::create_dir_all(&sce_sys).expect("sce_sys");
    let json = format!(r#"{{"titleId":"PPSA00000","downloadDataSize":{quota_mib}}}"#);
    std::fs::write(sce_sys.join("param.json"), json).expect("param.json");
    title.put(KB, &UNTOUCHED);
    title.put(POINT, &point("/download0"));
    title
}

// Windows-only until M2: the macOS host-service arm (docs/13 §4.1).
#[cfg(windows)]
#[test]
fn download_space_is_the_quota_less_the_files_kib() {
    let test = "space-download";
    let title = download_title(test, 1);
    let download = ampr_title::download_root(test);
    std::fs::create_dir_all(download.join("cache")).expect("folder");
    std::fs::write(download.join("a.bin"), vec![0u8; 3000]).expect("file");
    std::fs::write(download.join("cache/b.bin"), b"b").expect("file");
    assert_eq!(title.call(LIBRARY, DOWNLOAD, &[0, KB]), PARAMETER);
    assert_eq!(title.call(LIBRARY, DOWNLOAD, &[POINT, 0]), PARAMETER);
    assert_eq!(
        title.get::<8>(KB),
        UNTOUCHED,
        "nothing written on a refusal"
    );
    assert_eq!(title.call(LIBRARY, DOWNLOAD, &[POINT, KB]), 0);
    // 1 MiB = 1024 KiB, less 3 KiB (3000 bytes rounded up) and 1 KiB (1 byte).
    assert_eq!(u64::from_le_bytes(title.get::<8>(KB)), 1020);
    title.put(POINT, &point("/download1"));
    assert_eq!(title.call(LIBRARY, DOWNLOAD, &[POINT, KB]), NOT_MOUNTED);
}

#[test]
fn a_title_without_download_data_has_no_space() {
    let test = "space-no-quota";
    let title = download_title(test, 0);
    assert_eq!(title.call(LIBRARY, DOWNLOAD, &[POINT, KB]), 0);
    assert_eq!(title.get::<8>(KB), [0; 8]);
}

// Windows-only until M2: the macOS host-service arm (docs/13 §4.1).
#[cfg(windows)]
#[test]
fn a_full_quota_answers_zero() {
    let test = "space-full";
    let title = download_title(test, 1);
    let download = ampr_title::download_root(test);
    std::fs::write(download.join("big.bin"), vec![0u8; 1 << 21]).expect("file");
    assert_eq!(title.call(LIBRARY, DOWNLOAD, &[POINT, KB]), 0);
    assert_eq!(title.get::<8>(KB), [0; 8], "2 MiB used of a 1 MiB quota");
}
