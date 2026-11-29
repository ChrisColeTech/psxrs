use psxrs_package::formats::folder::{self, Presence};
use psxrs_package::model::{Console, Layout, SourceKind};

fn root(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("psxrs-folder-{}-{name}", std::process::id()))
}

#[test]
fn layouts_are_recognized_by_required_facts() {
    let ps4 = folder::detect(Presence {
        root_eboot: true,
        root_module: true,
        sfo: true,
        ..Presence::default()
    })
    .expect("PS4 layout");
    assert_eq!((ps4.console, ps4.layout), (Console::Ps4, Layout::Plain));

    let ps5 = folder::detect(Presence {
        json: true,
        app0: true,
        source_eboot: true,
        ..Presence::default()
    })
    .expect("PS5 dump layout");
    assert_eq!((ps5.console, ps5.layout), (Console::Ps5, Layout::Dumped));
    assert!(
        folder::detect(Presence {
            json: true,
            app0: true,
            ..Presence::default()
        })
        .is_none()
    );
}

#[test]
fn ps5_dump_folder_probes_metadata_and_icon() {
    let root = root("ps5");
    let sys = root.join("sce_sys");
    std::fs::create_dir_all(root.join("app0")).expect("app0");
    std::fs::create_dir_all(root.join("source")).expect("source");
    std::fs::create_dir_all(&sys).expect("sce_sys");
    std::fs::write(root.join("source/eboot.bin"), b"self").expect("eboot");
    std::fs::write(sys.join("icon0.png"), b"png").expect("icon");
    std::fs::write(
        sys.join("param.json"),
        br#"{"titleId":"PPSA38500","contentId":"EP1004-PPSA38500_00-GRANDTHEFTAUTO00","contentVersion":"01.002.001","localizedParameters":{"defaultLanguage":"en-US","en-US":{"titleName":"Grand Theft Auto VI"}}}"#,
    )
    .expect("param");
    let game = psxrs_package::probe(&root).expect("probe");
    assert_eq!(game.console, Console::Ps5);
    assert_eq!(game.layout, Layout::Dumped);
    assert_eq!(game.source.kind, SourceKind::Folder);
    assert_eq!(game.title_id, "PPSA38500");
    assert_eq!(game.icon_png, b"png");
    std::fs::remove_dir_all(root).expect("remove");
}

#[test]
fn ps4_folder_probes_content_id_from_sfo() {
    let root = root("ps4");
    let sys = root.join("sce_sys");
    std::fs::create_dir_all(root.join("sce_module")).expect("module");
    std::fs::create_dir_all(&sys).expect("sce_sys");
    std::fs::write(root.join("eboot.bin"), b"self").expect("eboot");
    std::fs::write(sys.join("icon0.png"), b"png").expect("icon");
    let sfo = sfo(&[
        ("TITLE", "A Game"),
        ("TITLE_ID", "CUSA00001"),
        ("APP_VER", "01.00"),
        ("CONTENT_ID", "UP0000-CUSA00001_00-0000000000000000"),
    ]);
    std::fs::write(sys.join("param.sfo"), sfo).expect("sfo");
    let game = psxrs_package::probe(&root).expect("probe");
    assert_eq!(game.console, Console::Ps4);
    assert_eq!(game.content_id, "UP0000-CUSA00001_00-0000000000000000");
    std::fs::remove_dir_all(root).expect("remove");
}

fn sfo(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut keys = Vec::new();
    let mut values = Vec::new();
    let mut rows = Vec::new();
    for (key, value) in entries {
        let mut row = [0u8; 16];
        row[0..2].copy_from_slice(&(keys.len() as u16).to_le_bytes());
        row[2..4].copy_from_slice(&0x0404u16.to_le_bytes());
        row[4..8].copy_from_slice(&(value.len() as u32 + 1).to_le_bytes());
        row[8..12].copy_from_slice(&(value.len() as u32 + 1).to_le_bytes());
        row[12..16].copy_from_slice(&(values.len() as u32).to_le_bytes());
        rows.extend_from_slice(&row);
        keys.extend_from_slice(key.as_bytes());
        keys.push(0);
        values.extend_from_slice(value.as_bytes());
        values.push(0);
    }
    let key_at = 0x14 + rows.len() as u32;
    let data_at = key_at + keys.len() as u32;
    let mut out = b"\0PSF\x01\x01\0\0".to_vec();
    out.extend_from_slice(&key_at.to_le_bytes());
    out.extend_from_slice(&data_at.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    out.extend_from_slice(&rows);
    out.extend_from_slice(&keys);
    out.extend_from_slice(&values);
    out
}
