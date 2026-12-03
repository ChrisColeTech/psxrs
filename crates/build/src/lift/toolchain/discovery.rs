//! Explicit override, relocated distribution, then the existing developer installation.
use crate::lift::model::LiftError;
use std::path::{Path, PathBuf};

pub(super) fn resolve(
    explicit: Option<PathBuf>,
    executable: &Path,
    developer: &Path,
) -> Result<PathBuf, LiftError> {
    let bundled = executable
        .parent()
        .map(|parent| parent.join("toolchain/llvm-mingw"));
    let root = explicit
        .or_else(|| bundled.filter(|path| path.exists()))
        .unwrap_or_else(|| developer.to_path_buf());
    let clang = if root.is_file() {
        root
    } else {
        root.join("bin/clang.exe")
    };
    if !clang.is_file() {
        return Err(LiftError(format!(
            "llvm-mingw clang is missing at {}",
            clang.display()
        )));
    }
    Ok(clang)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compiler_precedence_relocation_spaces_and_invalid_override() {
        let root =
            std::env::temp_dir().join(format!("psxrs compiler spaces {}", std::process::id()));
        let exe = root.join("relocated release/psxrs-build.exe");
        let bundle = root.join("relocated release/toolchain/llvm-mingw");
        let developer = root.join("developer toolchain");
        let explicit = root.join("explicit toolchain");
        let install = |path: &Path| {
            std::fs::create_dir_all(path.join("bin")).unwrap();
            std::fs::write(path.join("bin/clang.exe"), b"fixture").unwrap();
        };
        install(&developer);
        assert_eq!(
            resolve(None, &exe, &developer).unwrap(),
            developer.join("bin/clang.exe")
        );
        install(&bundle);
        assert_eq!(
            resolve(None, &exe, &developer).unwrap(),
            bundle.join("bin/clang.exe")
        );
        install(&explicit);
        assert_eq!(
            resolve(Some(explicit.clone()), &exe, &developer).unwrap(),
            explicit.join("bin/clang.exe")
        );
        let file = explicit.join("bin/clang.exe");
        assert_eq!(resolve(Some(file.clone()), &exe, &developer).unwrap(), file);
        assert!(resolve(Some(root.join("missing override")), &exe, &developer).is_err());
        std::fs::remove_file(bundle.join("bin/clang.exe")).unwrap();
        assert!(
            resolve(None, &exe, &developer).is_err(),
            "broken bundle must not silently use developer tools"
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
