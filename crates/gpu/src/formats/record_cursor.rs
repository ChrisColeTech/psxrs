//! Where a reader is in a diagnostic record (`compute_record.rs`, `draw_record.rs`), and the
//! record's name for its errors: each names the byte and the field.

pub(super) struct Cursor<'a> {
    pub bytes: &'a [u8],
    pub at: usize,
    /// "a compute record", "a draw record".
    pub what: &'static str,
}

impl<'a> Cursor<'a> {
    pub fn new(bytes: &'a [u8], what: &'static str) -> Self {
        Self { bytes, at: 0, what }
    }

    pub fn take(&mut self, count: usize, field: &str) -> Result<&'a [u8], String> {
        let end = self
            .at
            .checked_add(count)
            .filter(|end| *end <= self.bytes.len());
        let Some(end) = end else {
            let (what, at) = (self.what, self.at);
            return Err(format!("{what} at byte {at:#x}, field {field}: cut short"));
        };
        let taken = &self.bytes[self.at..end];
        self.at = end;
        Ok(taken)
    }

    pub fn word(&mut self, field: &str) -> Result<u32, String> {
        let bytes = self.take(4, field)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub fn long(&mut self, field: &str) -> Result<u64, String> {
        Ok(u64::from(self.word(field)?) | u64::from(self.word(field)?) << 32)
    }

    pub fn words<const N: usize>(&mut self, field: &str) -> Result<[u32; N], String> {
        let mut words = [0; N];
        for word in &mut words {
            *word = self.word(field)?;
        }
        Ok(words)
    }

    /// A length as a `long`, then that many bytes.
    pub fn bytes_of(&mut self, field: &str) -> Result<Vec<u8>, String> {
        let what = self.what;
        let length = usize::try_from(self.long(field)?)
            .map_err(|_| format!("{what}'s {field} longer than memory"))?;
        Ok(self.take(length, field)?.to_vec())
    }

    /// A blob count, then for each its guest address, its length and its bytes.
    pub fn blobs(&mut self) -> Result<Vec<(u64, Vec<u8>)>, String> {
        let count = self.word("blob count")?;
        let mut blobs = Vec::new();
        for _ in 0..count {
            let address = self.long("blob address")?;
            blobs.push((address, self.bytes_of("blob")?));
        }
        Ok(blobs)
    }
}

/// `blobs` as `Cursor::blobs` reads them.
pub(super) fn put_blobs(out: &mut Vec<u8>, blobs: &[(u64, Vec<u8>)]) {
    out.extend_from_slice(&(blobs.len() as u32).to_le_bytes());
    for (address, bytes) in blobs {
        out.extend_from_slice(&address.to_le_bytes());
        out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        out.extend_from_slice(bytes);
    }
}
