//! A dispatch program that doesn't compile is refused with what the shader track needs: its
//! address, hash, the translator's reason and the dispatch's user words. With no device.

use super::not_compiled;

#[test]
fn a_compile_refusal_names_the_program_and_the_user_words() {
    let text = not_compiled(
        (0x10_59cf_4800, 0x6071_1e70),
        &[0xfbd0_3600, 0x68, 7],
        "gfx10 shader at byte 0x1f0: v_readlane_b32",
    );
    for part in [
        "at 0x1059cf4800",
        "(hash 60711e70)",
        "doesn't compile: gfx10 shader at byte 0x1f0: v_readlane_b32",
        "user words [fbd03600, 00000068, 00000007]",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
}
