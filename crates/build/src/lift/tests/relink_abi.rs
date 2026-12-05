//! Opt-in (`PSXRS_LIFT_PROBE`), W-ABI: what used to need a full build is a relink. The kept
//! header is generated again (a comment in it changes nothing), and a chunk whose object is gone,
//! or whose source changed, is compiled again and nothing else; with parts, they are linked
//! again around it.

use super::package::build;
use super::{edit, probe};

#[test]
fn a_changed_header_or_a_lost_object_is_a_relink() {
    if !probe() {
        return;
    }
    for split in [false, true] {
        let game = build(&format!("abi-{split}"), split, false, true);
        edit(&game.data.join("psxrs_cpu.h"), |text| {
            format!("// a comment\n{text}")
        });
        let done = game.relinked(Some(&game.player)).expect("header");
        assert_eq!((done.compiled, done.parts), (0, false), "{done:?}");
        let mut objects = std::fs::read_dir(game.data.join("objects")).expect("objects");
        let object = objects.next().expect("an object").expect("entry").path();
        std::fs::remove_file(&object).expect("remove");
        // compiled, or taken from the object cache, in the stage
        let done = game.relinked(Some(&game.player)).expect("object");
        assert_eq!((done.linked, done.compiled), (Some(3), 1), "{done:?}");
        assert_eq!(done.parts, split, "{done:?}");
        assert!(object.is_file(), "the lost object is back");
        assert!(game.play().starts_with("DONE"), "{}", game.data.display());
    }
}
