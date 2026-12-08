//! The B-0 probe: the five x86-64 shapes lowered to arm64, held against the documented AArch64
//! encodings, the recordings gate that refuses by name without the Windows recorder (§2.4), and
//! one end-to-end run of the self-contained shapes (`add`/load/store) from a linked Mach-O.

use std::collections::BTreeMap;

use iced_x86::{Decoder, DecoderOptions, Instruction};
use relinker::arm64::{recordings, translate};

fn decode(bytes: &[u8], ip: u64) -> Instruction {
    let mut decoder = Decoder::with_ip(64, bytes, ip, DecoderOptions::NONE);
    let instruction = decoder.decode();
    assert!(!instruction.is_invalid(), "fixture did not decode");
    instruction
}

#[test]
fn add_r64_r64_lowers_to_add_shifted_register() {
    // add rdi, rsi -> add x0, x0, x1 = 0x8b010000 (sf=1, ADD, Rn=x0, Rm=x1, Rd=x0).
    let bytes = translate(&decode(&[0x48, 0x01, 0xF7], 0x1000), "probe").expect("add lowers");
    assert_eq!(bytes, [0x00, 0x00, 0x01, 0x8B]);
}

#[test]
fn load_mov_r64_from_r64_plus_disp_lowers_to_ldr() {
    // mov rax, [rdx] -> ldr x0, [x2] = 0xf9400040.
    let bytes = translate(&decode(&[0x48, 0x8B, 0x02], 0x1000), "probe").expect("load lowers");
    assert_eq!(bytes, [0x40, 0x00, 0x40, 0xF9]);

    // mov rax, [rdx+8] -> ldr x0, [x2, #8] = 0xf9400440 (imm12 = 1 at bits 21:10).
    let bytes =
        translate(&decode(&[0x48, 0x8B, 0x42, 0x08], 0x1000), "probe").expect("load lowers");
    assert_eq!(bytes, [0x40, 0x04, 0x40, 0xF9]);
}

#[test]
fn store_mov_to_r64_plus_disp_lowers_to_str() {
    // mov [rdx], rdi -> str x0, [x2] = 0xf9000040.
    let bytes = translate(&decode(&[0x48, 0x89, 0x3A], 0x1000), "probe").expect("store lowers");
    assert_eq!(bytes, [0x40, 0x00, 0x00, 0xF9]);
}

#[test]
fn je_rel8_lowers_to_b_eq() {
    // je +2 (next ip 0x1002) targets 0x1004 -> imm19 = 1 -> b.eq = 0x54000020.
    let bytes = translate(&decode(&[0x74, 0x02], 0x1000), "probe").expect("je lowers");
    assert_eq!(bytes, [0x20, 0x00, 0x00, 0x54]);
}

#[test]
fn call_lowers_to_bl_and_ret_lowers_to_ret() {
    // call at 0x2000 targeting 0x2100 -> imm26 = 64 -> bl = 0x94000040.
    let bytes =
        translate(&decode(&[0xE8, 0xFB, 0x00, 0x00, 0x00], 0x2000), "probe").expect("call lowers");
    assert_eq!(bytes, [0x40, 0x00, 0x00, 0x94]);

    // ret -> ret x30 = 0xd65f03c0.
    let bytes = translate(&decode(&[0xC3], 0x3000), "probe").expect("ret lowers");
    assert_eq!(bytes, [0xC0, 0x03, 0x5F, 0xD6]);
}

#[test]
fn shapes_outside_the_five_refuse_by_name() {
    // `sub` has no lowering yet, and `add rax, rbx` uses a register outside the probe's map.
    let sub = translate(&decode(&[0x48, 0x29, 0xF7], 0x1000), "probe");
    assert!(sub.is_err());
    assert_eq!(sub.expect_err("sub refused").field, "arm64 lowering");

    let rbx = translate(&decode(&[0x48, 0x01, 0xD8], 0x1000), "probe");
    assert!(rbx.is_err());
    assert_eq!(
        rbx.expect_err("rbx refused").field,
        "arm64 lowering register"
    );
}

#[test]
fn recordings_gate_refuses_by_name_without_a_recording() {
    // §2.4's Windows-recorded native results are absent on this Mac, so the comparison must
    // refuse by name rather than fabricate a pass.
    let observed = BTreeMap::from([("rax".to_owned(), 42u64)]);
    let outcome = recordings::compare("add", &observed);
    assert_eq!(
        outcome,
        Err(relinker::arm64::recordings::RecordingError::NoRecordings {
            shape: "add".to_owned(),
        })
    );
}

#[cfg(target_os = "macos")]
#[test]
fn emitted_arm64_runs_from_a_linked_macho() {
    use std::process::Command;

    // add rdi,rsi; mov [rdx],rdi; mov rax,[rdx]; ret  ->  compute a+b, store it, return it.
    let code = [0x48, 0x01, 0xF7, 0x48, 0x89, 0x3A, 0x48, 0x8B, 0x02, 0xC3];
    let mut decoder = Decoder::with_ip(64, &code, 0x1000, DecoderOptions::NONE);
    let mut source = String::from(".globl _probe\n.p2align 2\n_probe:\n");
    while decoder.can_decode() {
        let instruction = decoder.decode();
        assert!(!instruction.is_invalid());
        let bytes = translate(&instruction, "probe fixture").expect("self-contained shape lowers");
        assert_eq!(bytes.len(), 4);
        let mut word = [0u8; 4];
        word.copy_from_slice(&bytes);
        source.push_str(&format!(".inst 0x{:08x}\n", u32::from_le_bytes(word)));
    }
    // The words above are add x0,x0,x1; str x0,[x2]; ldr x0,[x2]; ret.
    assert!(source.contains("0x8b010000"));

    let root = std::env::temp_dir().join(format!("psxrs-arm64-probe-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("temp dir");
    std::fs::write(root.join("probe.s"), &source).expect("write probe.s");
    std::fs::write(
        root.join("main.c"),
        "#include <stdio.h>\n\
         long probe(long a, long b, long *p);\n\
         int main(void) { long buf = 0; long r = probe(20, 22, &buf);\n\
         printf(\"result=%ld stored=%ld\\n\", r, buf);\n\
         return (r == 42 && buf == 42) ? 0 : 1; }\n",
    )
    .expect("write main.c");

    let object = root.join("probe.o");
    let assemble = Command::new("clang")
        .args(["-c", "-arch", "arm64"])
        .arg(root.join("probe.s"))
        .arg("-o")
        .arg(&object)
        .output()
        .expect("assemble");
    assert!(
        assemble.status.success(),
        "assemble: {}",
        String::from_utf8_lossy(&assemble.stderr)
    );

    let disassembly = Command::new("otool")
        .args(["-tv"])
        .arg(&object)
        .output()
        .expect("otool");
    let sequence = String::from_utf8_lossy(&disassembly.stdout);
    for mnemonic in ["add\tx0, x0, x1", "str\tx0, [x2]", "ldr\tx0, [x2]", "ret"] {
        assert!(
            sequence.contains(mnemonic),
            "otool missing {mnemonic}: {sequence}"
        );
    }

    let binary = root.join("probe");
    let link = Command::new("clang")
        .args(["-arch", "arm64"])
        .arg(&object)
        .arg(root.join("main.c"))
        .arg("-o")
        .arg(&binary)
        .output()
        .expect("link");
    assert!(
        link.status.success(),
        "link: {}",
        String::from_utf8_lossy(&link.stderr)
    );

    let run = Command::new(&binary).output().expect("run");
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success(), "probe returned non-zero: {stdout}");
    assert!(
        stdout.contains("result=42 stored=42"),
        "probe output: {stdout}"
    );
    // The disassembly is what the report carries: the emitted arm64 named by otool.
    println!("{sequence}");
}
