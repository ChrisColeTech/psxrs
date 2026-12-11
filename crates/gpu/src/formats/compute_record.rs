//! One gfx7 compute dispatch kept with the guest memory it can read
//! (`PSXRS_DIAG_COMPUTE_RECORD`, docs/waves/W2c.md §3), as its file holds it, little-endian:
//!
//! | bytes | field |
//! |---|---|
//! | 8 | magic `PSXRSCR1` |
//! | 12 | the group size (`COMPUTE_NUM_THREAD_*`) |
//! | 4 | `COMPUTE_PGM_RSRC2` |
//! | 12 | the dispatch's group count |
//! | 4 | which dispatch of the program this is (1 for its first) |
//! | 4 + 4n | the user words the waves get |
//! | 4 + n | the program's code |
//! | 4 | the blob count, then for each: 8 its guest address, 8 its length, its bytes |

use crate::constants::compute_record::RECORD_MAGIC;

/// A recorded dispatch.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ComputeRecord {
    pub group: [u32; 3],
    pub resources: u32,
    pub groups: [u32; 3],
    pub dispatch: u32,
    pub user: Vec<u32>,
    pub code: Vec<u8>,
    /// Guest memory by address, in rising order, none overlapping.
    pub blobs: Vec<(u64, Vec<u8>)>,
}

/// Where a reader is in a record, and the record's name for its errors.
struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Cursor<'_> {
    fn take(&mut self, count: usize, field: &str) -> Result<&[u8], String> {
        let end = self
            .at
            .checked_add(count)
            .filter(|end| *end <= self.bytes.len());
        let Some(end) = end else {
            let at = self.at;
            return Err(format!(
                "a compute record at byte {at:#x}, field {field}: cut short"
            ));
        };
        let taken = &self.bytes[self.at..end];
        self.at = end;
        Ok(taken)
    }

    fn word(&mut self, field: &str) -> Result<u32, String> {
        let bytes = self.take(4, field)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn long(&mut self, field: &str) -> Result<u64, String> {
        Ok(u64::from(self.word(field)?) | u64::from(self.word(field)?) << 32)
    }

    fn words<const N: usize>(&mut self, field: &str) -> Result<[u32; N], String> {
        let mut words = [0; N];
        for word in &mut words {
            *word = self.word(field)?;
        }
        Ok(words)
    }
}

impl ComputeRecord {
    /// The record as its file holds it.
    pub fn to_bytes(&self) -> Vec<u8> {
        let blobs: usize = self.blobs.iter().map(|it| 16 + it.1.len()).sum();
        let mut out = Vec::with_capacity(64 + 4 * self.user.len() + self.code.len() + blobs);
        out.extend_from_slice(RECORD_MAGIC);
        let header = self.group.iter().chain([&self.resources]);
        let header = header.chain(&self.groups).chain([&self.dispatch]);
        header.for_each(|word| out.extend_from_slice(&word.to_le_bytes()));
        out.extend_from_slice(&(self.user.len() as u32).to_le_bytes());
        self.user
            .iter()
            .for_each(|word| out.extend_from_slice(&word.to_le_bytes()));
        out.extend_from_slice(&(self.code.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.code);
        out.extend_from_slice(&(self.blobs.len() as u32).to_le_bytes());
        for (address, bytes) in &self.blobs {
            out.extend_from_slice(&address.to_le_bytes());
            out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
            out.extend_from_slice(bytes);
        }
        out
    }

    /// A record read back, or what is wrong with it (the byte and the field).
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let mut cursor = Cursor { bytes, at: 0 };
        if cursor.take(8, "magic")? != RECORD_MAGIC {
            return Err("a compute record at byte 0x0, field magic: not PSXRSCR1".into());
        }
        let group = cursor.words("group")?;
        let resources = cursor.word("resources")?;
        let groups = cursor.words("groups")?;
        let dispatch = cursor.word("dispatch")?;
        let count = cursor.word("user count")? as usize;
        let user = (0..count)
            .map(|_| cursor.word("user"))
            .collect::<Result<_, _>>()?;
        let length = cursor.word("code length")? as usize;
        let code = cursor.take(length, "code")?.to_vec();
        let count = cursor.word("blob count")?;
        let mut blobs = Vec::new();
        for _ in 0..count {
            let address = cursor.long("blob address")?;
            let length = usize::try_from(cursor.long("blob length")?)
                .map_err(|_| "a compute record's blob longer than memory".to_owned())?;
            blobs.push((address, cursor.take(length, "blob")?.to_vec()));
        }
        Ok(Self {
            group,
            resources,
            groups,
            dispatch,
            user,
            code,
            blobs,
        })
    }
}
