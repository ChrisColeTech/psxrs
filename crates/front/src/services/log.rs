use std::io::Write;
use std::path::Path;

pub fn append(path: &Path, line: &str) -> Result<(), String> {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| format!("{}: open log: {error}", path.display()))?;
    writeln!(file, "{line}").map_err(|error| format!("{}: write log: {error}", path.display()))
}
