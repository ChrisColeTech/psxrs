//! The readers for the files PS5 shaders are stored in, over files built here.
#![allow(clippy::expect_used, clippy::panic)]

mod agc_support;

use agc_support::{CODE, FOOTER_OFFSET, HASH, effect, elf, object, put, text};
use shader::gfx10::WaveSize;
use shader::{
    AgcProgram, AgcRegister, AgcStage, Error, find_agc_programs, read_agc_effect, read_agc_elf,
};

fn code(words: [u32; 3]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// Asserts an error in file `f` at this offset and field.
fn refused<T: std::fmt::Debug>(result: Result<T, Error>, expected: usize, name: &str) {
    match &result {
        Err(Error::Container {
            file,
            offset,
            field,
            ..
        }) if file == "f" && *offset == expected && *field == name => {
            let message = result.expect_err("an error").to_string();
            let start = format!("f at byte 0x{expected:x}, field {name}: ");
            assert!(message.starts_with(&start), "{message}");
        }
        other => panic!("{name} at 0x{expected:x}: {other:?}"),
    }
}

#[test]
fn an_elf_gives_its_exact_code_and_its_object() {
    let bytes = elf(&text(CODE, HASH), &object(1, false, HASH));
    let program = read_agc_elf("f", &bytes).expect("reads");
    // The three instructions, without the padding and the debug block that follow them.
    assert_eq!(program.code, code(CODE));
    assert_eq!((program.code_offset, program.hash), (64, HASH));
    assert_eq!(program.object_offset, 64 + FOOTER_OFFSET + 48);
    let shader = &program.shader;
    assert_eq!(shader.stage, AgcStage::Pixel);
    let register = |index, value| AgcRegister { index, value };
    assert_eq!(shader.context, [register(0x1b6, 2)]);
    assert_eq!(shader.shader.len(), 3);
    assert_eq!(shader.shader[0], register(0x8a, 7));
    let specials = shader.specials;
    assert_eq!(specials.geometry_control, register(0x25b, 5));
    assert_eq!(specials.user_data_range, [1, 9]);
    assert_eq!(specials.output_primitive, register(0x29b, 2));
    assert_eq!(specials.user_vgprs, register(0x262, 3));
    let input = shader.inputs[0];
    assert_eq!(shader.inputs.len(), 2);
    assert_eq!(
        (input.id(), input.hardware_mapping(), input.elements()),
        (2, 0x0f, 4)
    );
    assert_eq!(shader.outputs[0].id(), 0x0f);
}

#[test]
fn each_stage_keeps_its_wave_size_in_its_own_place() {
    let stages = [AgcStage::Compute, AgcStage::Pixel, AgcStage::Geometry];
    for (number, stage) in stages.into_iter().enumerate() {
        for (narrow, wave) in [(false, WaveSize::Wave64), (true, WaveSize::Wave32)] {
            let object = object(number as u8, narrow, HASH);
            let program = read_agc_elf("f", &elf(&text(CODE, HASH), &object)).expect("reads");
            assert_eq!((program.shader.stage, program.shader.wave), (stage, wave));
        }
    }
}

#[test]
fn an_effect_gives_both_stages_past_an_odd_chunk() {
    let vertex = elf(&text(CODE, HASH), &object(2, false, HASH));
    let pixel = elf(&text(CODE, HASH), &object(1, false, HASH));
    let found = read_agc_effect("f", &effect(&vertex, &pixel)).expect("reads");
    assert_eq!(found.vertex.shader.stage, AgcStage::Geometry);
    assert_eq!(found.pixel.shader.stage, AgcStage::Pixel);
    // RIFF and chunk headers, the odd chunk, the part table and the names come first.
    assert_eq!(found.vertex.code_offset, 12 + 12 + 8 + 32 + 12 + 64);

    let swapped = read_agc_effect("f", &effect(&pixel, &vertex));
    refused(swapped, 12 + 12 + 8 + 32 + 12, "stage");
    let mut gap = effect(&vertex, &pixel);
    put(&mut gap, 12 + 12 + 8, &33_u32.to_le_bytes());
    refused(read_agc_effect("f", &gap), 32, "agc part offset");
    let mut other = effect(&vertex, &pixel);
    put(&mut other, 24, b"gnm ");
    refused(read_agc_effect("f", &other), 12, "agc chunk");
}

/// An executable: objects first, then each program's bytes.
fn executable(objects: &[Vec<u8>], texts: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = vec![0xcc; 16];
    bytes.extend(objects.concat());
    bytes.extend(texts.concat());
    bytes
}

#[test]
fn an_executables_objects_find_their_code_by_hash() {
    let other = [0xbf80_0000, 0xbf81_0000, 0xbf9f_0000];
    let objects = [object(0, false, 5), object(2, true, HASH)];
    let texts = [text(CODE, HASH), text(other, 5), text(CODE, HASH)];
    let bytes = executable(&objects, &texts);
    let found: Vec<AgcProgram> = find_agc_programs("f", &bytes).expect("reads").programs;
    let start = 16 + objects.concat().len();
    let size = texts[0].len();
    let places: Vec<_> = found
        .iter()
        .map(|program| (program.object_offset, program.code_offset))
        .collect();
    assert_eq!(places, [(16, start + size), (16 + objects[0].len(), start)]);
    assert_eq!(found[0].code, code(other));

    // Two programs with one hash, a footer without an object, an object without a footer.
    let clash = [text(CODE, HASH), text(other, HASH), text(other, 5)];
    let clash = find_agc_programs("f", &executable(&objects, &clash));
    refused(clash, start + size, "code");
    let spare = find_agc_programs("f", &executable(&objects[..1], &texts));
    refused(spare, 16 + objects[0].len() + FOOTER_OFFSET, "footer");
    let missing = find_agc_programs("f", &executable(&objects, &texts[..1]));
    refused(missing, 16, "program checksum");
}

#[test]
fn an_object_of_a_fused_half_is_listed_and_may_leave_its_footer() {
    let mut half = object(2, false, HASH);
    put(&mut half, 0x5a, &[6]);
    let objects = [object(0, false, 5), half];
    let other = [0xbf80_0000, 0xbf81_0000, 0xbf9f_0000];
    let found = find_agc_programs(
        "f",
        &executable(&objects, &[text(CODE, HASH), text(other, 5)]),
    );
    let found = found.expect("reads");
    assert_eq!(found.programs.len(), 1);
    assert_eq!(found.unread, [(16 + objects[0].len(), 6)]);
    assert_eq!(found.unmatched_footers, 1);
    // One unread object can't account for two spare footers.
    let texts = [text(CODE, HASH), text(other, 5), text(CODE, 9)];
    let spare = find_agc_programs("f", &executable(&objects, &texts));
    let first_spare = 16 + objects.concat().len() + FOOTER_OFFSET;
    refused(spare, first_spare, "footer");
}

/// GTA VI: a block of constants follows the code at the next multiple of 16, and the footer
/// gives its size at +24. The debug block comes after it.
#[test]
fn a_constant_block_comes_before_the_debug_block() {
    const LONG: usize = 48;
    let mut text = vec![0; LONG + 48];
    put(&mut text, 0, &code(CODE));
    put(&mut text, 16, &[0x3e; 16]);
    put(&mut text, 32, b"sl00");
    put(&mut text, LONG, b"barefoot");
    for (offset, word) in [(8, HASH), (16, 1), (20, 12), (24, 16)] {
        put(&mut text, LONG + offset, &word.to_le_bytes());
    }
    let mut long = object(1, false, HASH);
    put(&mut long, 0x44, &((LONG + 48) as u32).to_le_bytes());
    put(&mut long, 0x74, &(0x2100_0000 | LONG as u32).to_le_bytes());
    let program = read_agc_elf("f", &elf(&text, &long)).expect("reads");
    assert_eq!(program.code, code(CODE));
    // Without the block's size, the debug block isn't where the footer says.
    put(&mut text, LONG + 24, &[0]);
    refused(
        read_agc_elf("f", &elf(&text, &long)),
        64 + 16,
        "debug block signature",
    );
}

#[test]
fn a_damaged_file_names_its_offset_and_field() {
    let (good_text, good_object) = (text(CODE, HASH), object(1, false, HASH));
    let object_start = 64 + good_text.len();
    let footer = 64 + FOOTER_OFFSET;
    let text_with = |offset: usize, value: &[u8]| {
        let mut text = good_text.clone();
        put(&mut text, offset, value);
        read_agc_elf("f", &elf(&text, &good_object))
    };
    refused(text_with(16, b"sl01"), 64 + 16, "debug block signature");
    refused(text_with(FOOTER_OFFSET, b"B"), footer, "footer signature");
    refused(
        text_with(FOOTER_OFFSET + 8, &[0]),
        footer + 8,
        "footer hash",
    );
    refused(
        text_with(FOOTER_OFFSET + 20, &[13]),
        footer + 20,
        "code size",
    );
    refused(
        text_with(FOOTER_OFFSET + 20, &[36]),
        footer + 20,
        "code size",
    );

    let object_with = |offset: usize, value: &[u8]| {
        let mut object = good_object.clone();
        put(&mut object, offset, value);
        read_agc_elf("f", &elf(&good_text, &object))
    };
    let at = |offset: usize| object_start + offset;
    refused(object_with(4, &[0x17]), at(0), "shader object signature");
    refused(object_with(0x5a, &[7]), at(0x5a), "stage");
    refused(object_with(0x18, &[0]), at(0x18), "context registers");
    refused(object_with(0x5b, &[200]), at(0x60), "context registers");
    refused(object_with(0x58, &[47]), at(0x58), "special registers size");
    refused(object_with(0x44, &[1]), 64, ".shader_text");
    refused(object_with(0x74, &[1]), at(0x20), "program checksum");
    refused(object_with(0x60, &[0]), at(0x18), "pixel wave size");

    let mut machine = elf(&good_text, &good_object);
    put(&mut machine, 0x12, &[62]);
    refused(read_agc_elf("f", &machine), 0x12, "ELF machine");
    let short = &elf(&good_text, &good_object)[..100];
    assert!(matches!(
        read_agc_elf("f", short),
        Err(Error::Container {
            field: "section headers",
            ..
        })
    ));
}
