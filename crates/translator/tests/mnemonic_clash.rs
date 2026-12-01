#![allow(clippy::unwrap_used)]

//! iced gives some unrelated instructions one mnemonic. A lowering picked by mnemonic must tell
//! them apart by their operands, so every such mnemonic is listed here with who handles it.

use std::collections::{BTreeMap, BTreeSet};

use iced_x86::{Code, EncodingKind, OpCodeOperandKind as Kind};

fn is_string(code: Code) -> bool {
    let kinds = code.op_code().op_kinds();
    kinds.contains(&Kind::seg_rSI) || kinds.contains(&Kind::es_rDI)
}

fn mentions(code: Code, names: &[&str]) -> bool {
    let kinds = code.op_code().op_kinds().iter();
    kinds
        .map(|kind| format!("{kind:?}"))
        .any(|kind| names.iter().any(|name| kind.starts_with(name)))
}

/// The mnemonics for which some 64-bit legacy or VEX opcode has `property` and another does not.
fn mixed(property: impl Fn(Code) -> bool) -> BTreeSet<String> {
    let mut seen = BTreeMap::<String, BTreeSet<bool>>::new();
    for code in Code::values() {
        let encoding = code.op_code().encoding();
        if code.op_code().mode64() && matches!(encoding, EncodingKind::Legacy | EncodingKind::VEX) {
            let mnemonic = format!("{:?}", code.mnemonic());
            seen.entry(mnemonic).or_default().insert(property(code));
        }
    }
    let both = seen.into_iter().filter(|(_, values)| values.len() == 2);
    both.map(|(mnemonic, _)| mnemonic).collect()
}

#[test]
fn only_the_known_mnemonics_name_unrelated_instructions() {
    let strings: Vec<_> = mixed(is_string).into_iter().collect();
    assert_eq!(strings, ["Cmpsd", "Movsd"], "`lower_string::is_string`");
    let vectors: Vec<_> = mixed(|code| mentions(code, &["xmm", "ymm", "mm_"]))
        .into_iter()
        .collect();
    // The string pair again; their vector forms are the ones with a register operand.
    assert_eq!(vectors, ["Cmpsd", "Movsd"], "`simd::lower`");
    let special: Vec<_> = mixed(|code| mentions(code, &["seg_reg", "cr_", "dr_", "tr_"]))
        .into_iter()
        .collect();
    assert_eq!(special, ["Mov"], "`lower_misc::has_segment_register`");
}
