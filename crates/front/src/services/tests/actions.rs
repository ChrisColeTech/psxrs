use super::*;

#[test]
fn pipe_routes_to_the_keyboard_actions_and_preserves_capture_compatibility() {
    for (line, action) in [
        ("controls", Action::Help),
        ("cap 60", Action::Cap(Some(60))),
        ("set fps_limit 0", Action::Cap(Some(0))),
        ("fullscreen 1", Action::Fullscreen(Some(true))),
        ("diagnostics", Action::Diagnostics),
        ("cheats", Action::Cheats),
        ("record start", Action::Record),
        ("shot", Action::Capture(CaptureKind::Window, None)),
        ("shot window", Action::Capture(CaptureKind::Window, None)),
        (
            "fullres",
            Action::Capture(CaptureKind::FullResolution, None),
        ),
        ("game-shot", Action::Capture(CaptureKind::Game, None)),
    ] {
        assert!(
            matches!(parse(line), Ok(Command::Action(found)) if found == action),
            "{line}"
        );
    }
    assert!(
        matches!(parse("capture captures/a.png"), Ok(Command::Capture(path))
        if path == std::path::Path::new("captures/a.png"))
    );
    for line in [
        "cap 30",
        "set fps_limit NaN",
        "fullscreen true",
        "run fps_limit 0",
        "touch 1 2 NaN",
        "touch 1 2 inf",
    ] {
        assert!(parse(line).is_err(), "{line}");
    }
}
