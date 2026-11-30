//! The resumable per-file checkpoint of the full package/folder hash run (docs/06 §2): one
//! tab-separated row per file (path, size, verified bytes) under the ignored workspace `build`
//! area, rewritten on every update so a rerun skips verified files and resumes partial ones.

use std::collections::HashMap;
use std::path::PathBuf;

pub struct Checkpoint {
    file: PathBuf,
    records: HashMap<String, (u64, u64)>,
}

impl Checkpoint {
    /// Opens (or starts) the checkpoint named `key` under `<workspace>/build`.
    pub fn open(area: &std::path::Path, key: &str) -> std::io::Result<Self> {
        std::fs::create_dir_all(area)?;
        let file = area.join(format!("pkg5_full_verify_{key}.tsv"));
        let mut records = HashMap::new();
        if let Ok(text) = std::fs::read_to_string(&file) {
            for row in text.lines() {
                let mut parts = row.split('\t');
                let (Some(path), Some(size), Some(verified)) =
                    (parts.next(), parts.next(), parts.next())
                else {
                    continue;
                };
                if let (Ok(size), Ok(verified)) = (size.parse::<u64>(), verified.parse::<u64>()) {
                    records.insert(path.to_string(), (size, verified));
                }
            }
        }
        Ok(Self { file, records })
    }

    /// The byte count already verified for `path`, or 0 when the row is missing or stale.
    pub fn verified(&self, path: &str, size: u64) -> u64 {
        match self.records.get(path) {
            Some((recorded, done)) if *recorded == size => *done,
            _ => 0,
        }
    }

    /// Upserts one row and rewrites the checkpoint file.
    pub fn record(&mut self, path: &str, size: u64, verified: u64) -> std::io::Result<()> {
        self.records.insert(path.to_string(), (size, verified));
        let mut rows: Vec<(&String, &(u64, u64))> = self.records.iter().collect();
        rows.sort_by(|a, b| a.0.cmp(b.0));
        let mut text = String::new();
        for (path, (size, verified)) in rows {
            text.push_str(&format!("{path}\t{size}\t{verified}\n"));
        }
        std::fs::write(&self.file, text)
    }
}
