use std::path::{Path, PathBuf};
use std::process::Command;

use rspirv::spirv::{MAGIC_NUMBER, Op};
use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile_dispatch};

#[path = "support/dispatch.rs"]
mod dispatch;

const SLICE: [u8; 16] = [
    0x82, 0x00, 0x02, 0x34, 0x00, 0x10, 0x70, 0xe0, 0x01, 0x00, 0x00, 0x80, 0x00, 0x00, 0x81, 0xbf,
];

fn module() -> Result<Vec<u32>, shader::Error> {
    let user_data = vec![0, 0, 256, 0];
    let module = compile_dispatch(&ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Compute,
        code: SLICE.to_vec(),
        registers: ShaderRegisters::compute(user_data.clone()),
    })?;
    Ok(dispatch::spirv(&module, &user_data))
}

fn opcodes(words: &[u32]) -> Vec<u16> {
    let mut result = Vec::new();
    let mut offset = 5;
    while offset < words.len() {
        let instruction = words[offset];
        let word_count = (instruction >> 16) as usize;
        assert!(
            word_count > 0,
            "zero-width SPIR-V instruction at word {offset}"
        );
        result.push(instruction as u16);
        offset += word_count;
    }
    assert_eq!(offset, words.len());
    result
}

#[test]
fn module_has_stable_slice_structure() -> Result<(), shader::Error> {
    let words = module()?;
    assert_eq!(words[0], MAGIC_NUMBER);
    assert_eq!(words[1], 0x0001_0300);
    let ops = opcodes(&words);
    for required in [
        Op::EntryPoint,
        Op::ExecutionMode,
        Op::Decorate,
        Op::MemberDecorate,
        Op::ShiftLeftLogical,
        Op::ShiftRightLogical,
        Op::AccessChain,
        Op::Store,
        // The store is bounded by the buffer's length (GCN's range, decision D4).
        Op::ArrayLength,
        Op::ULessThan,
    ] {
        assert!(ops.contains(&(required as u16)), "missing {required:?}");
    }
    assert_eq!(ops.iter().filter(|&&op| op == Op::Store as u16).count(), 1);
    assert_eq!(words.len(), 193);
    let fingerprint = words.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, word| {
        (hash ^ u64::from(*word)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    // DEV5-FL: the length is asked at the function's entry (`draw_lengths.rs`), before the
    // store's index is made; the same 193 words in another order.
    assert_eq!(fingerprint, 0xe843_ab0a_060b_3ed7);
    Ok(())
}

fn validator() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("PSXRS_SPIRV_VAL") {
        return Some(path.into());
    }
    let projects = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(3)?;
    let nxrs = projects.join("RecompLauncherEngine/build/tools/vksdk-x/Bin/spirv-val.exe");
    nxrs.is_file().then_some(nxrs)
}

#[test]
fn module_is_spirv_val_clean_when_nxrs_toolchain_is_available()
-> Result<(), Box<dyn std::error::Error>> {
    let Some(validator) = validator() else {
        return Ok(());
    };
    let path = std::env::temp_dir().join(format!("psxrs-x3-{}.spv", std::process::id()));
    let bytes: Vec<u8> = module()?
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect();
    std::fs::write(&path, bytes)?;
    let output = Command::new(validator)
        .args(["--target-env", "vulkan1.3"])
        .arg(&path)
        .output()?;
    let _ = std::fs::remove_file(&path);
    assert!(
        output.status.success(),
        "spirv-val failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}
