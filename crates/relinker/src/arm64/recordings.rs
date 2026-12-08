//! The B-0 comparison against §2.4's recorded native results.
//!
//! B-0's acceptance (docs/13 §5.2) is "zero field mismatches against Lane A's result over the
//! probe's cases", and §2.4's reference for the integer family is the executed native x86 result.
//! On this Mac there is no Windows recorder and no x86 CPU (§2.4), so those recordings do not
//! exist yet. This module reads the recordings as a data file in the same `data/` convention the
//! translator harnesses use, and refuses by name when a shape has no recording; it never
//! fabricates a pass.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// Directory, under the relinker crate, holding the recordings (§2.4's `data/` convention).
pub const RECORDINGS_DIR: &str = "tests/data";
/// The Windows-recorded native results, one `<shape>\t<field>\t<value>` line per field. The five
/// shapes the probe lowers are `add`, `load`, `store`, `je` and `call`.
pub const RECORDINGS_FILE: &str = "native_recordings.tsv";

/// The absolute path the comparison reads, resolved from the crate manifest.
pub fn recordings_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(RECORDINGS_DIR)
        .join(RECORDINGS_FILE)
}

/// One recorded field value: a register, flag or memory slot of one shape.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Recording {
    pub shape: String,
    pub field: String,
    pub value: u64,
}

/// A field the emitted arm64 produced that differs from its recording, or did not produce at all.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Mismatch {
    pub field: String,
    pub observed: Option<u64>,
    pub recorded: u64,
}

/// Why the recordings comparison could not be checked on this host.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RecordingError {
    /// No recorded rows exist for `shape`: the file is absent or has no row for that shape.
    NoRecordings { shape: String },
    /// The recordings file exists but cannot be read or parsed.
    Unreadable { path: PathBuf, reason: String },
}

impl fmt::Display for RecordingError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRecordings { shape } => write!(output, "no recordings for {shape}"),
            Self::Unreadable { path, reason } => {
                write!(output, "recordings {} unreadable: {reason}", path.display())
            }
        }
    }
}

impl std::error::Error for RecordingError {}

/// Compare `shape`'s recorded fields against the emitted arm64 run's `observed` values. Refuses
/// by name when `shape` has no recording on this host.
pub fn compare(
    shape: &str,
    observed: &BTreeMap<String, u64>,
) -> Result<Vec<Mismatch>, RecordingError> {
    compare_at(&recordings_path(), shape, observed)
}

/// `compare` with an explicit recordings path, for the tests and a later recorder.
pub fn compare_at(
    path: &Path,
    shape: &str,
    observed: &BTreeMap<String, u64>,
) -> Result<Vec<Mismatch>, RecordingError> {
    let recorded = rows_for(path, shape)?;
    if recorded.is_empty() {
        return Err(RecordingError::NoRecordings {
            shape: shape.to_owned(),
        });
    }
    let mut mismatches = Vec::new();
    for row in recorded {
        let value = observed.get(&row.field).copied();
        if value != Some(row.value) {
            mismatches.push(Mismatch {
                field: row.field,
                observed: value,
                recorded: row.value,
            });
        }
    }
    Ok(mismatches)
}

/// The recorded rows for `shape`. An absent file means "nothing recorded" (not an error), so the
/// caller refuses by name; a present but unreadable file is an error that names the path.
fn rows_for(path: &Path, shape: &str) -> Result<Vec<Recording>, RecordingError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(RecordingError::Unreadable {
                path: path.to_path_buf(),
                reason: error.to_string(),
            });
        }
    };
    Ok(parse(&text, path)?
        .into_iter()
        .filter(|row| row.shape == shape)
        .collect())
}

fn parse(text: &str, path: &Path) -> Result<Vec<Recording>, RecordingError> {
    let mut rows = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut columns = line.split('\t');
        let (shape, field, value) = match (columns.next(), columns.next(), columns.next()) {
            (Some(shape), Some(field), Some(value)) => (shape, field, value),
            _ => {
                return Err(RecordingError::Unreadable {
                    path: path.to_path_buf(),
                    reason: format!("line {}: expected shape<TAB>field<TAB>value", index + 1),
                });
            }
        };
        let value =
            u64::from_str_radix(value.trim().trim_start_matches("0x"), 16).map_err(|error| {
                RecordingError::Unreadable {
                    path: path.to_path_buf(),
                    reason: format!("line {}: {error}", index + 1),
                }
            })?;
        rows.push(Recording {
            shape: shape.to_owned(),
            field: field.to_owned(),
            value,
        });
    }
    Ok(rows)
}
