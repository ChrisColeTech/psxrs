//! A tool that fails says how it ended, even when it prints nothing. The tools here are batch
//! files in place of clang.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::{identity, link, split_link};

/// An access violation, as the signed number `exit /b` takes.
const CRASHED: i32 = 0xc000_0005_u32.cast_signed();

/// A new folder with a stand-in for clang: it prints `says` as its error output, unless that is
/// empty, and ends with `code`.
pub(in crate::lift) fn tool(name: &str, code: i32, says: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("psxrs-tool-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let print = match says {
        "" => String::new(),
        says => format!("@echo {says} 1>&2\r\n"),
    };
    let tool = root.join("clang.bat");
    std::fs::write(&tool, format!("{print}@exit /b {code}\r\n")).unwrap();
    (root, tool)
}

fn linked(tool: &Path, root: &Path) -> String {
    let error = link(tool, root, &[root.join("a.o")]).unwrap_err();
    error.to_string()
}

#[test]
fn a_silent_tool_gives_its_exit_code() {
    let (root, tool) = tool("silent", 7, "");
    assert_eq!(
        linked(&tool, &root),
        "lift link failed: exit code: 7, and it printed no error"
    );
    let split = split_link::run(Command::new(&tool), "lift-part-00.dll").unwrap_err();
    let expected = "lift link of lift-part-00.dll failed: exit code: 7, and it printed no error \
                    (in this folder: ";
    let split = split.to_string();
    assert!(split.starts_with(expected), "{split}");
    assert!(split.contains("clang.bat"), "the command is named: {split}");
    let version = identity(&tool).unwrap_err();
    assert_eq!(
        version.to_string(),
        "llvm-mingw clang --version failed: exit code: 7, and it printed no error"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_crash_is_in_hex() {
    let (root, tool) = tool("crashed", CRASHED, "");
    assert_eq!(
        linked(&tool, &root),
        "lift link failed: exit code: 0xc0000005, and it printed no error"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_tool_that_prints_gives_its_exit_code_and_its_message() {
    let (root, tool) = tool("message", 1, "no such symbol");
    assert_eq!(
        linked(&tool, &root),
        "lift link failed: exit code: 1: no such symbol"
    );
    std::fs::remove_dir_all(root).unwrap();
}
