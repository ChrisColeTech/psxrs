use shader::{
    Error as ShaderError, Generation, ShaderBinary, ShaderRegisters, ShaderStage, WordPath,
    compile_dispatch, decode,
};

const SLICE: [u8; 16] = [
    0x82, 0x00, 0x02, 0x34, 0x00, 0x10, 0x70, 0xe0, 0x01, 0x00, 0x00, 0x80, 0x00, 0x00, 0x81, 0xbf,
];

fn binary(generation: Generation, code: Vec<u8>) -> ShaderBinary {
    ShaderBinary {
        generation,
        stage: ShaderStage::Compute,
        code,
        registers: ShaderRegisters::compute(vec![0x0060_0000, 0, 4096, 0x0002_491c]),
    }
}

#[test]
fn known_generation_bytes_normalize_to_identical_ir() -> Result<(), ShaderError> {
    let gfx7 = decode(&binary(Generation::Gfx7, SLICE.to_vec()))?;
    let gfx10 = decode(&binary(Generation::Gfx10, SLICE.to_vec()))?;
    assert_eq!(gfx7, gfx10);
    // The lane-on flag every program starts with, then the constant 2, the thread id, the
    // shifted offset and the buffer.
    assert_eq!(gfx7.values.len(), 5);
    assert_eq!(gfx7.block.len(), 2);
    Ok(())
}

#[test]
fn discovers_constant_descriptor_and_binding() -> Result<(), ShaderError> {
    let module = compile_dispatch(&binary(Generation::Gfx7, SLICE.to_vec()))?;
    assert_eq!(module.constants().len(), 1);
    assert_eq!(module.constants()[0].1, 2);
    assert_eq!(module.resources().buffers.len(), 1);
    let buffer = &module.resources().buffers[0];
    assert_eq!(buffer.location, WordPath::user_data(0));
    assert_eq!(buffer.descriptor, Some([0x0060_0000, 0, 4096, 0x0002_491c]));
    assert_eq!((buffer.descriptor_set, buffer.binding), (0, 0));
    Ok(())
}

#[test]
fn malformed_and_unsupported_code_names_generation_offset_and_field() {
    let truncated = decode(&binary(Generation::Gfx7, SLICE[..8].to_vec()));
    assert!(matches!(
        truncated,
        Err(ShaderError::Decode {
            generation: Generation::Gfx7,
            offset: 8,
            field: "instruction",
            ..
        })
    ));

    let mut unsupported = SLICE;
    unsupported[3] = 0x32;
    let error = decode(&binary(Generation::Gfx10, unsupported.to_vec()));
    assert!(error.is_err_and(|error| {
        let text = error.to_string();
        text.contains("gfx10 shader at byte 0x0") && text.contains("VOP2 opcode")
    }));
}

#[test]
fn trailing_padding_and_short_user_data_are_rejected() {
    let mut padded = SLICE.to_vec();
    padded.extend_from_slice(&[0; 4]);
    let error = decode(&binary(Generation::Gfx7, padded));
    assert!(error.is_err_and(|error| error.to_string().contains("field padding")));

    let mut missing = binary(Generation::Gfx10, SLICE.to_vec());
    missing.registers.user_sgprs = vec![0; 3];
    assert!(matches!(
        compile_dispatch(&missing),
        Err(ShaderError::MissingUserSgpr {
            base: 0,
            available: 3
        })
    ));
}
