use psxrs_package::{Console, open_executables};

fn root(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("psxrs-executables-{}-{name}", std::process::id()))
}

#[test]
fn dumped_layout_discovers_only_main_and_bundled_modules() {
    let root = root("dumped");
    let source = root.join("source");
    let modules = source.join("sce_module");
    let sys = root.join("sce_sys");
    std::fs::create_dir_all(root.join("app0")).expect("app0");
    std::fs::create_dir_all(&modules).expect("modules");
    std::fs::create_dir_all(&sys).expect("sys");
    std::fs::write(source.join("eboot.bin"), b"\x7fELFmain").expect("main");
    std::fs::write(modules.join("game.prx"), b"\x7fELFprx").expect("prx");
    std::fs::write(modules.join("second.SPRX"), b"\x7fELFsprx").expect("sprx");
    std::fs::write(modules.join("notes.txt"), b"ignored").expect("notes");
    std::fs::write(sys.join("icon0.png"), b"png").expect("icon");
    std::fs::write(
        sys.join("param.json"),
        br#"{"titleId":"PPSA00001","contentId":"UP0000-PPSA00001_00-0000000000000000","contentVersion":"01.000.000","localizedParameters":{"defaultLanguage":"en-US","en-US":{"titleName":"Fixture"}}}"#,
    )
    .expect("metadata");
    let opened = open_executables(&root).expect("open executables");
    assert_eq!(opened.game.console, Console::Ps5);
    let paths: Vec<&str> = opened.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(
        paths,
        vec!["eboot.bin", "sce_module/game.prx", "sce_module/second.SPRX"]
    );
    assert!(opened.files[0].is_main);
    std::fs::remove_dir_all(root).expect("remove");
}

#[test]
fn plain_layout_reads_ps4_executables() {
    let root = root("plain");
    let modules = root.join("sce_module");
    let sys = root.join("sce_sys");
    std::fs::create_dir_all(&modules).expect("modules");
    std::fs::create_dir_all(&sys).expect("sys");
    std::fs::write(root.join("eboot.bin"), b"\x7fELFmain").expect("main");
    std::fs::write(modules.join("owned.prx"), b"\x7fELFmodule").expect("module");
    std::fs::write(sys.join("icon0.png"), b"png").expect("icon");
    std::fs::write(
        sys.join("param.sfo"),
        sfo(&[
            ("TITLE", "Fixture"),
            ("TITLE_ID", "CUSA00001"),
            ("APP_VER", "01.00"),
            ("CONTENT_ID", "UP0000-CUSA00001_00-0000000000000000"),
        ]),
    )
    .expect("metadata");
    let opened = open_executables(&root).expect("open executables");
    assert_eq!(opened.game.console, Console::Ps4);
    assert_eq!(opened.files.len(), 2);
    std::fs::remove_dir_all(root).expect("remove");
}

fn sfo(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut keys = Vec::new();
    let mut values = Vec::new();
    let mut rows = Vec::new();
    for (key, value) in entries {
        let mut row = [0u8; 16];
        row[..2].copy_from_slice(&(keys.len() as u16).to_le_bytes());
        row[2..4].copy_from_slice(&0x0404u16.to_le_bytes());
        row[4..8].copy_from_slice(&(value.len() as u32 + 1).to_le_bytes());
        row[8..12].copy_from_slice(&(value.len() as u32 + 1).to_le_bytes());
        row[12..].copy_from_slice(&(values.len() as u32).to_le_bytes());
        rows.extend_from_slice(&row);
        keys.extend_from_slice(key.as_bytes());
        keys.push(0);
        values.extend_from_slice(value.as_bytes());
        values.push(0);
    }
    let key_at = 0x14 + rows.len() as u32;
    let data_at = key_at + keys.len() as u32;
    let mut output = b"\0PSF\x01\x01\0\0".to_vec();
    output.extend_from_slice(&key_at.to_le_bytes());
    output.extend_from_slice(&data_at.to_le_bytes());
    output.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    output.extend_from_slice(&rows);
    output.extend_from_slice(&keys);
    output.extend_from_slice(&values);
    output
}
