/// A shader binary-info record found inside a file, and where its code is.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EmbeddedProgram {
    /// Byte offset of the record's signature.
    pub info_offset: usize,
    /// Byte offset of the first instruction, when the code sits directly before the record.
    pub code_offset: Option<usize>,
    pub code_bytes: usize,
    /// The record's four-bit shader type field, as stored.
    pub kind: u8,
    pub version: u8,
    pub hash: u64,
    pub crc32: u32,
}
