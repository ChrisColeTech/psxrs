use std::sync::Mutex;

use super::{BLOCK, Blocks, read};
use crate::FileSource;

/// A file in memory that counts its host reads.
struct Counted {
    bytes: Vec<u8>,
    reads: usize,
}

impl FileSource for Counted {
    fn size(&self) -> Result<u64, String> {
        Ok(self.bytes.len() as u64)
    }

    fn read_at(&mut self, offset: u64, out: &mut [u8]) -> Result<usize, String> {
        self.reads += 1;
        self.bytes.read_at(offset, out)
    }
}

fn file(length: usize) -> Counted {
    let bytes = (0..length)
        .map(|at| ((at * 13) ^ (at >> 9)) as u8)
        .collect();
    Counted { bytes, reads: 0 }
}

/// Every read gives exactly the file's bytes; neighbours and a sequential stream are served
/// from the blocks the first read brought, and a read across missing blocks is one host read.
#[test]
fn reads_come_from_kept_blocks_and_are_exact() {
    let blocks = Mutex::new(Blocks::default());
    let length = (BLOCK * 3 + 1000) as usize;
    let mut source = file(length);
    let expected = source.bytes.clone();
    let get = |source: &mut Counted, offset: usize, size: usize| {
        let mut out = vec![0xaa; size];
        let got = read(&blocks, (7, source), offset as u64, &mut out);
        (got, out)
    };
    let (got, out) = get(&mut source, 100, 4096);
    assert_eq!((got, &out[..]), (4096, &expected[100..4196]));
    assert_eq!(source.reads, 1);
    // Sequential and near reads inside that block: no host read.
    let (got, out) = get(&mut source, 4196, 60_000);
    assert_eq!((got, &out[..]), (60_000, &expected[4196..64_196]));
    assert_eq!(source.reads, 1);
    // Across the rest of the file: blocks 1 to 3 in one host read, the last one short, and
    // the read stops at the file's end.
    let from = BLOCK as usize - 10;
    let (got, out) = get(&mut source, from, length);
    assert_eq!(got, length - from);
    assert_eq!(&out[..got], &expected[from..]);
    assert_eq!(source.reads, 2);
    // Past the end: nothing.
    assert_eq!(get(&mut source, length + 5, 16).0, 0);
}

/// Another file id never shares blocks, and a failed host read gives 0.
#[test]
fn files_do_not_share_blocks() {
    struct Failing;
    impl FileSource for Failing {
        fn size(&self) -> Result<u64, String> {
            Ok(0)
        }
        fn read_at(&mut self, _: u64, _: &mut [u8]) -> Result<usize, String> {
            Err("gone".into())
        }
    }
    let blocks = Mutex::new(Blocks::default());
    let mut first = file(5000);
    let mut out = [0u8; 8];
    assert_eq!(read(&blocks, (1, &mut first), 0, &mut out), 8);
    assert_eq!(read(&blocks, (2, &mut Failing), 0, &mut out), 0);
}
