use std::path::{Path, PathBuf};

use super::output;

/// Publishes the actual adapter snapshot; no placeholder counters are substituted here.
pub fn write(root: &Path, snapshot: &str) -> Result<PathBuf, String> {
    let path = output::unique(root, crate::constants::actions::DIAGNOSTICS, "txt");
    output::publish(&path, snapshot.as_bytes())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    #[test]
    fn diagnostics_are_real_files_and_failures_name_the_path() {
        let root = std::env::temp_dir().join(format!("diagnostics-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("root");
        let snapshot = "backend lift\nthread 7 in_flight=1\naccepted_presents 42\n";
        let path = super::write(&root, snapshot).expect("write");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), snapshot);
        let obstacle = root.join("file");
        std::fs::write(&obstacle, "keep").expect("obstacle");
        let error = super::write(&obstacle, snapshot).expect_err("not a directory");
        assert!(error.contains("file"));
        assert_eq!(
            std::fs::read_to_string(&obstacle).expect("preserved"),
            "keep"
        );
        std::fs::remove_dir_all(root).expect("cleanup");
    }
}
