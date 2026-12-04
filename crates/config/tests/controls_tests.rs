use config::{Config, Controls};

/// nxrs's defaults when nothing is set, and when the file is absent.
#[test]
fn defaults_are_nxrs_defaults() {
    let wanted = Controls {
        button_layout: "switch".to_owned(),
        button_map: String::new(),
        rumble: true,
        rumble_gain: 1.0,
        rumble_min: 0.0,
    };
    assert_eq!(Controls::parse(""), wanted);
    assert_eq!(Controls::default(), wanted);
    let missing = std::env::temp_dir().join(format!("controls-{}-none.ini", std::process::id()));
    assert_eq!(Controls::load(&missing).expect("defaults"), wanted);
}

/// nxrs's aliases, ranges and fallbacks, read the way nxrs reads its ini.
#[test]
fn values_are_normalised_as_nxrs_does() {
    let text = "[window]\nwidth=800\n[Controls]\n; a comment\nbutton_layout = labels\n\
                button_map = South:A; east:b\nrumble=0\nrumble_gain=7\nrumble_min=0.95\n";
    let controls = Controls::parse(text);
    assert_eq!(controls.button_layout, "xbox");
    assert_eq!(
        controls.button_map, "South:A; east:b",
        "semicolons are not comments"
    );
    assert!(!controls.rumble);
    assert_eq!((controls.rumble_gain, controls.rumble_min), (3.0, 0.9));
    let text = "button_layout=gamecube\nrumble=yes\nrumble_gain=nan\nrumble_min=-1\n";
    let controls = Controls::parse(text);
    assert_eq!(
        controls.button_layout, "gamecube",
        "kept for the input layer to report"
    );
    assert!(controls.rumble, "anything but 0 is on");
    assert_eq!((controls.rumble_gain, controls.rumble_min), (1.0, 0.0));
    for alias in ["", "nintendo", "position", "positions"] {
        let line = format!("button_layout={alias}");
        assert_eq!(Controls::parse(&line).button_layout, "switch");
    }
}

/// Saving the window keeps the player's controls.
#[test]
fn saving_the_window_keeps_the_controls() {
    let path = std::env::temp_dir().join(format!("controls-{}-keep.ini", std::process::id()));
    let text = "[window]\nwidth=800\nheight=600\nfullscreen=false\n\n[Controls]\n\
                button_layout=xbox\nbutton_map=south:a\nrumble_gain=0.5\n";
    std::fs::write(&path, text).expect("write");
    let mut config = Config::load(&path).expect("load");
    config.width = 1024;
    config.save(&path).expect("save");
    let controls = Controls::load(&path).expect("controls");
    assert_eq!(
        (
            controls.button_layout.as_str(),
            controls.button_map.as_str()
        ),
        ("xbox", "south:a")
    );
    assert_eq!(controls.rumble_gain, 0.5);
    assert_eq!(Config::load(&path).expect("load").width, 1024);
    std::fs::remove_file(path).expect("remove");
}
