//! The compiler this host builds with. Windows resolves the bundled or developer llvm-mingw
//! `clang.exe` (explicit override, relocated distribution, then the existing installation); macOS
//! resolves `PSXRS_CC`, else `xcrun --find clang` (the Xcode command-line tools' Apple clang).
use crate::lift::model::LiftError;
#[cfg(windows)]
use std::path::Path;
use std::path::PathBuf;

/// The compiler this host builds with (docs/13 §4.6): the Windows llvm-mingw `clang.exe`, or the
/// Apple clang the Xcode command-line tools provide.
pub fn clang() -> Result<PathBuf, LiftError> {
    #[cfg(windows)]
    {
        resolve(
            std::env::var_os("PSXRS_LLVM_MINGW").map(PathBuf::from),
            &std::env::current_exe()?,
            Path::new(r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw"),
        )
    }
    #[cfg(not(windows))]
    {
        apple(std::env::var_os("PSXRS_CC").map(PathBuf::from))
    }
}

#[cfg(windows)]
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

/// The Apple clang the Xcode command-line tools provide: `PSXRS_CC`, else `xcrun --find clang`.
#[cfg(not(windows))]
pub(super) fn apple(explicit: Option<PathBuf>) -> Result<PathBuf, LiftError> {
    if let Some(path) = explicit {
        if !path.is_file() {
            return Err(LiftError(format!("clang is missing at {}", path.display())));
        }
        return Ok(path);
    }
    let result = std::process::Command::new("xcrun")
        .args(["--find", "clang"])
        .output()
        .map_err(|error| LiftError(format!("xcrun --find clang: {error}")))?;
    if !result.status.success() {
        return Err(LiftError(format!(
            "xcrun --find clang failed: {}",
            super::failure(&result)
        )));
    }
    let path = PathBuf::from(String::from_utf8_lossy(&result.stdout).trim());
    if !path.is_file() {
        return Err(LiftError(format!("clang is missing at {}", path.display())));
    }
    Ok(path)
}

#[cfg(test)]
#[cfg(windows)]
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

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    #[test]
    fn an_explicit_compiler_is_returned_and_a_missing_one_is_refused() {
        let root = std::env::temp_dir().join(format!("psxrs clang {}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let clang = root.join("clang");
        std::fs::write(&clang, b"fixture").unwrap();
        assert_eq!(apple(Some(clang.clone())).unwrap(), clang);
        let error = apple(Some(root.join("missing"))).unwrap_err();
        assert!(error.to_string().contains("missing"), "{error}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn xcrun_finds_the_command_line_tools_clang() {
        let clang = apple(None).unwrap();
        assert!(clang.is_file(), "{}", clang.display());
    }
}
