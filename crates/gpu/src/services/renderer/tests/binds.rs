//! A refusal the binding thread makes is answered a packet or more after its draw, so it
//! names the draw's programs; other errors pass as they are.

use super::named;
use crate::model::Error;

#[test]
fn a_refusal_from_the_binding_thread_names_the_draws_programs() {
    let refused = Error::Unsupported("a texture of kind 9".into());
    let named = named(refused, (0x12, 0xab)).to_string();
    let programs = "a draw of programs 0000000000000012 and 00000000000000ab";
    assert!(
        named.contains("a texture of kind 9") && named.contains(programs),
        "{named}"
    );
    let guest = named_guest();
    assert_eq!(guest, "a guest read");
}

fn named_guest() -> String {
    match named(Error::Guest("a guest read".into()), (1, 2)) {
        Error::Guest(what) => what,
        other => panic!("{other}"),
    }
}
