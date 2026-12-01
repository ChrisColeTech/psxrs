use super::*;

const BASE: u64 = 0x1000;
const SLOT: u64 = 0x1100;

fn function(start: u64, code: &[u8]) -> DecodedFunction {
    translator::decode_function("f", code, start, start + code.len() as u64).unwrap()
}

/// An instruction that reads `[rip + distance]`, at `at`, so that it reads `SLOT`.
fn reads(opcode: &[u8], at: u64) -> Vec<u8> {
    let next = at + opcode.len() as u64 + 4;
    [opcode, &(SLOT.wrapping_sub(next) as u32).to_le_bytes()].concat()
}

/// The points and counts for one function, with an import stub for `SLOT` at 0x1080.
fn found(code: &[u8], slots: &[u64], setjmps: &[u64]) -> (Vec<u64>, u64, u64) {
    let mut image = vec![0u8; 0x200];
    image[0x80..0x86].copy_from_slice(&reads(&[0xff, 0x25], 0x1080));
    let setjmps = setjmps.iter().copied().collect();
    let module = Module {
        image_base: BASE,
        image: &image,
        setjmp_slots: slots.iter().copied().collect(),
        setjmps: &setjmps,
    };
    let (mut points, mut counts) = (BTreeSet::new(), ResumeCounts::default());
    module.add(&function(BASE, code), &mut points, &mut counts);
    let points = points.into_iter().collect();
    (points, counts.setjmp_calls, counts.setjmp_unlisted)
}

#[test]
fn every_way_to_call_setjmp_lists_its_return_address() {
    // call 0x1080: the import stub, and a call to the function itself
    let direct = [0xe8, 0x7b, 0, 0, 0, 0xc3];
    assert_eq!(found(&direct, &[SLOT], &[]), (vec![0x1005], 1, 0));
    assert_eq!(found(&direct, &[], &[0x1080]), (vec![0x1005], 1, 0));
    // call [slot]
    let slot = reads(&[0xff, 0x15], BASE);
    assert_eq!(found(&slot, &[SLOT], &[]), (vec![0x1006], 1, 0));
    // Another import's stub, and another import's slot.
    assert_eq!(found(&direct, &[SLOT + 8], &[]), (vec![], 0, 0));
    assert_eq!(found(&slot, &[SLOT + 8], &[]), (vec![], 0, 0));
}

#[test]
fn a_setjmp_use_that_cannot_be_listed_is_counted() {
    // mov rax,[slot]; jmp 0x1080
    let pointer = reads(&[0x48, 0x8b, 0x05], BASE);
    assert_eq!(found(&pointer, &[SLOT], &[]), (vec![], 0, 1));
    let jump = [0xe9, 0x7b, 0, 0, 0];
    assert_eq!(found(&jump, &[SLOT], &[]), (vec![], 0, 1));
}
