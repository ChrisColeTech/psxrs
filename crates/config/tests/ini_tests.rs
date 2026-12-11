use config::Config;

fn path(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("config-{}-{name}.ini", std::process::id()))
}

#[test]
fn missing_file_uses_defaults() {
    let path = path("absent-file");
    let _ = std::fs::remove_file(&path);
    assert_eq!(Config::load(&path).expect("defaults"), Config::default());
}

#[test]
fn config_round_trips_through_atomic_file() {
    let path = path("roundtrip");
    let _ = std::fs::remove_file(&path);
    let config = Config {
        width: 1600,
        height: 900,
        fullscreen: true,
        fps_limit: 0,
    };
    config.save(&path).expect("save");
    assert_eq!(Config::load(&path).expect("load"), config);
    assert!(
        !path
            .with_file_name(format!(
                ".{}.tmp",
                path.file_name().expect("name").to_string_lossy()
            ))
            .exists()
    );
    std::fs::remove_file(path).expect("remove");
}

#[test]
fn config_atomically_replaces_an_existing_file() {
    let path = path("replace");
    std::fs::write(&path, "[window]\nwidth=800\nheight=600\nfullscreen=false\n")
        .expect("old fixture");
    let config = Config {
        width: 1920,
        height: 1080,
        fullscreen: false,
        fps_limit: 60,
    };
    config.save(&path).expect("replace");
    assert_eq!(Config::load(&path).expect("load"), config);
    std::fs::remove_file(path).expect("remove");
}

#[test]
fn malformed_values_name_path_and_field() {
    for (name, text, field) in [
        (
            "bool",
            "[window]\nwidth=800\nheight=600\nfullscreen=yes\n",
            "fullscreen",
        ),
        (
            "size",
            "[window]\nwidth=1\nheight=600\nfullscreen=false\n",
            "width",
        ),
        (
            "missing-fullscreen",
            "[window]\nwidth=800\nheight=600\n",
            "fullscreen",
        ),
        (
            "bad-cap",
            "[window]\nwidth=800\nheight=600\nfullscreen=false\nfps_limit=30\n",
            "fps_limit",
        ),
    ] {
        let path = path(name);
        std::fs::write(&path, text).expect("fixture");
        let error = Config::load(&path).expect_err("malformed").to_string();
        assert!(error.contains(&path.display().to_string()), "{error}");
        assert!(error.contains(field), "{error}");
        std::fs::remove_file(path).expect("remove");
    }
}

#[test]
fn lossless_migration_and_live_cap_save_preserve_future_settings() {
    let root = std::env::temp_dir().join(format!("host-config-{}", std::process::id()));
    std::fs::create_dir_all(root.join("game-a")).expect("a");
    std::fs::create_dir_all(root.join("game-b")).expect("b");
    let legacy = root.join("psxrs.ini");
    let old = concat!(
        "; owner settings\r\n[window]\r\nwidth=800\r\nheight=600\r\n",
        "fullscreen = false ; keep comment\r\nfuture = value\r\n[custom]\r\nanswer=42\r\n"
    );
    std::fs::write(&legacy, old).expect("legacy");
    let a = root.join("game-a/psxrs.ini");
    let b = root.join("game-b/psxrs.ini");
    config::inherit(&a, &legacy).expect("inherit a");
    config::inherit(&b, &legacy).expect("inherit b");
    let mut config = Config::load(&a).expect("load a");
    assert_eq!(config.fps_limit, 60);
    config.fps_limit = 0;
    config.fullscreen = true;
    config.save(&a).expect("save");
    config::inherit(&a, &legacy).expect("not repeated");
    let text = std::fs::read_to_string(&a).expect("read");
    assert!(text.contains("fullscreen = true ; keep comment\r\nfuture = value\r\n"));
    assert!(text.contains("fps_limit=0\r\n[custom]\r\nanswer=42\r\n"));
    assert!(text.starts_with("; owner settings\r\n"));
    assert_eq!(Config::load(&a).expect("restart"), config);
    assert_eq!(
        std::fs::read_to_string(&legacy).expect("legacy intact"),
        old
    );
    assert_eq!(std::fs::read_to_string(&b).expect("other game"), old);
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn invalid_save_does_not_damage_last_good_document() {
    let path = path("invalid-save");
    let _ = std::fs::remove_file(&path);
    Config::default().save(&path).expect("default");
    let old = std::fs::read(&path).expect("old");
    let config = Config {
        fps_limit: 30,
        ..Config::default()
    };
    assert!(config.save(&path).is_err());
    assert_eq!(std::fs::read(&path).expect("preserved"), old);
    std::fs::remove_file(path).expect("cleanup");
}
