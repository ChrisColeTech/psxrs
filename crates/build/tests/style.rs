//! The 200-line rule: every source file stays under 200 lines, every test file under 250, counted
//! wrapped at 100 columns (docs/00, code rules). Long data tables are data files, not Rust, so they
//! never hit this check. The exemptions table stays empty until a file earns a row with its reason.

use std::path::{Path, PathBuf};

const SOURCE_LIMIT: usize = 200;
const TEST_LIMIT: usize = 250;
const COLUMN: usize = 100;

fn repo_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    match manifest.ancestors().nth(2) {
        Some(root) => root.to_path_buf(),
        None => manifest.to_path_buf(),
    }
}

fn collect_sources(dir: &Path, extensions: &[&str], found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            // The repository's `/build` is ignored output, such as the MoltenVK checkout that
            // `scripts/build/moltenvk_mac.sh` builds there: none of it is psxrs's source.
            let output = path == repo_root().join("build");
            if output || path.file_name().is_some_and(|n| n == "target") {
                continue;
            }
            collect_sources(&path, extensions, found);
        } else if path
            .extension()
            .is_some_and(|e| extensions.iter().any(|known| e == *known))
        {
            found.push(path);
        }
    }
}

/// A line's wrapped length: how many lines it becomes at `COLUMN` columns.
fn wrapped_lines(line: &str) -> usize {
    let mut count = 0usize;
    let mut rest = line;
    while rest.chars().count() > COLUMN {
        let boundary = rest[..COLUMN].rfind(' ').map(|at| at + 1).unwrap_or(COLUMN);
        let split = rest
            .char_indices()
            .nth(boundary)
            .map(|(i, _)| i)
            .unwrap_or(rest.len());
        count += 1;
        rest = rest[split..].trim_start();
    }
    count + 1
}

fn count_lines(path: &Path) -> Result<usize, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(text.lines().map(wrapped_lines).sum())
}

fn is_test_file(path: &Path) -> bool {
    path.ancestors()
        .any(|a| a.file_name() == Some(std::ffi::OsStr::new("tests")))
}

/// That program ends processes by name or by ID, and either can be somebody else's. End a child
/// through its own handle, or let it end itself. Its name is in two parts here, because this
/// file is checked too.
#[test]
fn nothing_names_the_program_that_ends_processes_by_name_or_id() {
    let name = concat!("task", "kill");
    let mut files = Vec::new();
    let kinds = ["rs", "c", "cpp", "h", "m", "mm", "py", "ps1", "sh", "yml"];
    collect_sources(&repo_root(), &kinds, &mut files);
    files.retain(|path| {
        let bytes = std::fs::read(path).expect("a source");
        String::from_utf8_lossy(&bytes)
            .to_ascii_lowercase()
            .contains(name)
    });
    assert!(files.is_empty(), "{name} is named in {files:?}");
}

#[test]
fn every_source_file_is_within_its_line_limit() {
    let root = repo_root();
    let mut sources = Vec::new();
    collect_sources(&root, &["rs", "m", "mm", "sh"], &mut sources);
    assert!(
        sources.len() > 10,
        "the workspace has sources; found {}",
        sources.len()
    );

    let mut over = Vec::new();
    for path in &sources {
        let limit = if is_test_file(path) {
            TEST_LIMIT
        } else {
            SOURCE_LIMIT
        };
        match count_lines(path) {
            Ok(lines) if lines > limit => {
                over.push(format!("{}: {lines} lines (limit {limit})", path.display()));
            }
            Ok(_) => {}
            Err(e) => over.push(e),
        }
    }
    assert!(
        over.is_empty(),
        "files over the line limit:\n{}",
        over.join("\n")
    );
}
