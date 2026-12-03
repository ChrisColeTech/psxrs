use super::*;
use crate::services::capture::{Frame, write_png};

#[test]
fn relative_package_and_absolute_override_resolve_exactly_once() {
    let relative = Path::new("target/packages/fixture");
    let root = std::path::absolute(relative).expect("absolute run root");
    let path = resolve(&root, Path::new("captures/shot.png")).expect("resolve");
    assert_eq!(path, root.join("captures/shot.png"));
    assert_eq!(resolve(&root, &path).expect("absolute unchanged"), path);
    let override_root = std::env::temp_dir().join("isolated game");
    let override_path = resolve(&override_root, Path::new("shot.png")).expect("override");
    assert_eq!(override_path, override_root.join("shot.png"));
}

#[test]
fn actual_png_publication_is_collision_safe_and_bad_frames_leave_no_file() {
    let root = std::env::temp_dir().join(format!("host-png-{}", std::process::id()));
    let first = unique(&root, "game", "png");
    let second = unique(&root, "game", "png");
    assert_ne!(first, second);
    let frame = Frame {
        width: 2,
        height: 1,
        bgra: vec![0, 0, 255, 255, 0, 255, 0, 255],
    };
    write_png(&first, &frame).expect("PNG");
    let before = std::fs::read(&first).expect("real file");
    let mut decoder = png::Decoder::new(std::io::Cursor::new(&before))
        .read_info()
        .expect("decode");
    let mut pixels = vec![0; decoder.output_buffer_size().expect("size")];
    let info = decoder.next_frame(&mut pixels).expect("pixels");
    assert_eq!((info.width, info.height), (2, 1));
    assert_eq!(&pixels[..6], &[255, 0, 0, 0, 255, 0]);
    assert!(
        write_png(&first, &frame)
            .expect_err("collision")
            .contains("game-")
    );
    assert_eq!(std::fs::read(&first).expect("old PNG retained"), before);
    let malformed = Frame {
        width: 2,
        height: 1,
        bgra: vec![0; 4],
    };
    assert!(write_png(&second, &malformed).is_err());
    assert!(!second.exists());
    let obstacle = root.join("not-a-folder");
    std::fs::write(&obstacle, "keep").expect("obstacle");
    assert!(write_png(&obstacle.join("out.png"), &frame).is_err());
    std::fs::remove_dir_all(root).expect("cleanup");
}
