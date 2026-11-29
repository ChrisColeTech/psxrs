use runtime_native::{ExceptionClass, classify_illegal_instruction, classify_manifest_fallback};

#[test]
fn synthetic_contexts_are_classified_without_execution() {
    assert_eq!(
        classify_illegal_instruction(0xC000_001D, &[0x66, 0x0F, 0x78, 0xC1, 8, 4]),
        ExceptionClass::Sse4aBitfield
    );
    assert_eq!(
        classify_illegal_instruction(0xC000_001D, &[0x0F, 0x01, 0xFC]),
        ExceptionClass::AmdOnly
    );
    assert_eq!(
        classify_illegal_instruction(0xC000_001D, &[0x0F, 0x0B]),
        ExceptionClass::UnknownIllegalInstruction
    );
    assert_eq!(
        classify_illegal_instruction(0xC000_0005, &[0x0F, 0x0B]),
        ExceptionClass::NotIllegalInstruction
    );
}

#[test]
fn relinker_fallback_names_enter_the_veh_classifier() {
    assert_eq!(
        classify_manifest_fallback("sse4a-or-amd-only"),
        Some(ExceptionClass::AmdOnly)
    );
    assert_eq!(
        classify_manifest_fallback("unknown-illegal-instruction"),
        Some(ExceptionClass::UnknownIllegalInstruction)
    );
    assert_eq!(classify_manifest_fallback("made-up-success"), None);
}
