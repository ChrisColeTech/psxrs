use psxrs_config::Config;

fn path(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("psxrs-config-{}-{name}.ini", std::process::id()))
}

#[test]
fn missing_file_uses_defaults() {
    let path = path("missing");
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
    std::fs::write(&path, "old").expect("old fixture");
    let config = Config {
        width: 1920,
        height: 1080,
        fullscreen: false,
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
        ("missing", "[window]\nwidth=800\nheight=600\n", "fullscreen"),
        (
            "unknown",
            "[window]\nwidth=800\nheight=600\nfullscreen=false\ngpu=1\n",
            "gpu",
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
