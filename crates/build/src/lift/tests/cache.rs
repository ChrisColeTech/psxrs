use super::*;
use crate::lift::toolchain::tool_failures::tool;

/// A compiler that ends without a message (a crash, or something that ended it) used to leave
/// nothing after "failed:". The unit is not cached.
#[test]
fn a_silent_compile_failure_gives_its_exit_code() {
    let (root, clang) = tool("compile", 1, "");
    let source = root.join("chunk_00067.c");
    let task = Task {
        source: source.clone(),
        key: "key".to_owned(),
    };
    let error = compile_one(&clang, &root, &root, &root, task).unwrap_err();
    assert_eq!(
        error,
        format!(
            "compile {} failed: exit code: 1, and it printed no error",
            source.display()
        )
    );
    assert!(!root.join("key.o").exists());
    std::fs::remove_dir_all(root).unwrap();
}
