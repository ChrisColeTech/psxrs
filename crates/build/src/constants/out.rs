/// Exit codes, the contract v2 shape (docs/03, written fully at X10).
#[expect(dead_code, reason = "verbs that succeed arrive with their slices")]
pub const EXIT_OK: i32 = 0;
pub const EXIT_FAILED: i32 = 1;
pub const EXIT_BAD_ARGUMENTS: i32 = 2;
