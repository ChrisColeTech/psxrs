use super::Codes;

/// Equal code has one number however often it is seen; code that differs in any byte, or only
/// in length, has another.
#[test]
fn equal_code_has_one_number_and_different_code_another() {
    let mut codes = Codes::default();
    let program: Vec<u8> = (0..4096u32).map(|it| (it * 13 + 7) as u8).collect();
    let first = codes.number(&program);
    assert_eq!(codes.number(&program.clone()), first);
    let mut changed = program.clone();
    changed[4000] ^= 1;
    let other = codes.number(&changed);
    assert_ne!(other, first);
    let shorter = codes.number(&program[..4092]);
    assert!(shorter != first && shorter != other);
    assert_eq!(codes.number(&program), first, "still the first's");
    assert_eq!(codes.number(&changed), other);
}
