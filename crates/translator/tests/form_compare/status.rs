//! MXCSR's exception flags (W-LIFT7). Every case's flags must be the host's, except in the forms
//! named here, whose lowering does not claim them. Each of those must still differ, so the list
//! stays exact: a form that newly differs fails, and so does one that no longer does.

use std::collections::BTreeSet;

/// The round forms the titles' census does not have: legacy ones, and the other widths.
pub const ROUND_FORMS: [&str; 11] = [
    "Roundps_xmm_xmmm128_imm8",
    "Roundps_xmm_xmmm128_imm8 m",
    "Roundpd_xmm_xmmm128_imm8",
    "Roundpd_xmm_xmmm128_imm8 m",
    "Roundss_xmm_xmmm32_imm8",
    "Roundss_xmm_xmmm32_imm8 m",
    "Roundsd_xmm_xmmm64_imm8",
    "Roundsd_xmm_xmmm64_imm8 m",
    "VEX_Vroundpd_xmm_xmmm128_imm8 m",
    "VEX_Vroundps_ymm_ymmm256_imm8 m",
    "VEX_Vroundpd_ymm_ymmm256_imm8 m",
];

/// All sixteen that mean something: the mode, MXCSR's own mode, and no inexact flag.
pub fn round_immediates() -> BTreeSet<i64> {
    (0..16).chain([0x1b, 0xe4, 255]).collect()
}

/// Predicates 8 to 31, which only AVX has, are compared in C. Their results match.
const COMPARES: [&str; 12] = [
    "VEX_Vcmpps_xmm_xmm_xmmm128_imm8",
    "VEX_Vcmpps_xmm_xmm_xmmm128_imm8 m",
    "VEX_Vcmpps_ymm_ymm_ymmm256_imm8",
    "VEX_Vcmpps_ymm_ymm_ymmm256_imm8 m",
    "VEX_Vcmpss_xmm_xmm_xmmm32_imm8",
    "VEX_Vcmpss_xmm_xmm_xmmm32_imm8 m",
    "VEX_Vcmppd_xmm_xmm_xmmm128_imm8",
    "VEX_Vcmppd_xmm_xmm_xmmm128_imm8 m",
    "VEX_Vcmppd_ymm_ymm_ymmm256_imm8",
    "VEX_Vcmppd_ymm_ymm_ymmm256_imm8 m",
    "VEX_Vcmpsd_xmm_xmm_xmmm64_imm8",
    "VEX_Vcmpsd_xmm_xmm_xmmm64_imm8 m",
];
const OTHERS: [&str; 18] = [
    // Worked out with a division and a square root, which report more than the instruction does.
    // Their approximated lanes are not compared: Intel's and AMD's differ.
    "VEX_Vrcpps_xmm_xmmm128",
    "VEX_Vrcpps_xmm_xmmm128 m",
    "VEX_Vrcpps_ymm_ymmm256",
    "VEX_Vrcpps_ymm_ymmm256 m",
    "VEX_Vrcpss_xmm_xmm_xmmm32",
    "VEX_Vrcpss_xmm_xmm_xmmm32 m",
    "VEX_Vrsqrtps_xmm_xmmm128",
    "VEX_Vrsqrtps_xmm_xmmm128 m",
    "VEX_Vrsqrtps_ymm_ymmm256",
    "VEX_Vrsqrtss_xmm_xmm_xmmm32",
    "VEX_Vrsqrtss_xmm_xmm_xmmm32 m",
    // Half-precision conversions in integer code, which reports nothing. Their results match.
    "VEX_Vcvtph2ps_xmm_xmmm64",
    "VEX_Vcvtph2ps_xmm_xmmm64 m",
    "VEX_Vcvtph2ps_ymm_xmmm128",
    "VEX_Vcvtph2ps_ymm_xmmm128 m",
    "VEX_Vcvtps2ph_xmmm64_xmm_imm8",
    "VEX_Vcvtps2ph_xmmm128_ymm_imm8",
    "VEX_Vcvtps2ph_xmmm128_ymm_imm8 m",
];

/// Every form whose flags may, and must, differ in some case.
pub fn unclaimed_forms() -> BTreeSet<&'static str> {
    COMPARES.into_iter().chain(OTHERS).collect()
}

/// Whether this case of `form` may have flags that are not the host's.
pub fn unclaimed(form: &str, case: &str) -> bool {
    let immediate = case.rsplit("imm=").next().and_then(|v| v.parse().ok());
    OTHERS.contains(&form)
        || (COMPARES.contains(&form) && immediate.is_some_and(|value: i64| value >= 8))
}

#[test]
fn only_the_named_forms_are_excused() {
    assert_eq!(unclaimed_forms().len(), COMPARES.len() + OTHERS.len());
    let compare = COMPARES[0];
    assert!(unclaimed(compare, "x [plain] imm=8"));
    assert!(!unclaimed(compare, "x [plain] imm=7"));
    assert!(unclaimed("VEX_Vrcpps_xmm_xmmm128", "x [a=b] imm=0"));
    // Like a listed form, but not listed.
    assert!(!unclaimed("Rcpps_xmm_xmmm128", "x [plain] imm=0"));
    assert!(!unclaimed(
        "VEX_Vroundps_xmm_xmmm128_imm8",
        "x [plain] imm=12"
    ));
}
