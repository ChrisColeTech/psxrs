use super::check;
use crate::lift::toolchain::{CPU_LEVEL, FLAGS};

#[test]
fn a_package_without_a_level_runs_and_an_unknown_level_is_refused() {
    assert_eq!(check(None), Ok(()));
    let error = check(Some("x86-64-v9")).unwrap_err();
    assert!(error.contains("x86-64-v9"), "{error}");
}

#[test]
fn the_recorded_level_is_the_one_the_code_is_built_for() {
    assert!(FLAGS.contains(&format!("-march={CPU_LEVEL}").as_str()));
    // The build machine and every machine psxrs is tested on have it.
    assert_eq!(check(Some(CPU_LEVEL)), Ok(()));
}
