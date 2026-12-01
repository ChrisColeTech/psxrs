use os::{Args, RegistryError, Value};

use super::{Answered, INTERVAL_MS, file_line};

const PATH: &[u8] = b"/app0/Text/text.ttb\0";
const ADDRESS: u64 = 0x1000;

/// Arguments whose only readable memory is `PATH`, up to and including its terminator.
struct Call([u64; 3]);

impl Args for Call {
    fn integer(&self, index: usize) -> Option<u64> {
        self.0.get(index).copied()
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let at = address.checked_sub(ADDRESS).unwrap_or(u64::MAX) as usize;
        let end = at.saturating_add(bytes.len());
        let source = PATH
            .get(at..end)
            .ok_or_else(|| RegistryError::new("test", "read", "past the path"))?;
        bytes.copy_from_slice(source);
        Ok(())
    }
}

fn line(nid: &str, arguments: [u64; 3], answer: u64) -> Option<String> {
    let result = Ok(Value::Integer(answer));
    file_line("libkernel", nid, 5, &Call(arguments), &result)
}

/// An open is named by its path, and reading the path touches nothing past its terminator.
#[test]
fn an_open_is_reported_by_its_path() {
    assert_eq!(
        line("1G3lF1Gg1k8", [ADDRESS, 0, 0], 7).as_deref(),
        Some("thread=5 open /app0/Text/text.ttb -> 0x7")
    );
}

#[test]
fn reads_seeks_and_closes_name_their_file_and_nothing_else_is_reported() {
    let read = line("Cg4srZ6TKbU", [7, 0x2000, 0x10000], 0x5e00);
    assert_eq!(
        read.as_deref(),
        Some("thread=5 read file=7 size=0x10000 -> 0x5e00")
    );
    let seek = line("oib76F-12fk", [7, 0, 2], 5376);
    assert_eq!(
        seek.as_deref(),
        Some("thread=5 seek file=7 offset=0x0 whence=2 -> 0x1500")
    );
    let close = line("UK2Tl2DWUns", [7, 0, 0], 0);
    assert_eq!(close.as_deref(), Some("thread=5 close file=7 -> 0x0"));
    assert_eq!(line("9UK1vLZQft4", [0, 0, 0], 0), None, "a mutex lock");
}

/// A count line covers everything since the one before it, however late it comes.
#[test]
fn answered_imports_are_counted_per_interval() {
    let answered = Answered::default();
    assert_eq!(answered.one(5), None);
    assert_eq!(answered.one(INTERVAL_MS), Some((2, INTERVAL_MS)));
    assert_eq!(answered.one(INTERVAL_MS + 1), None);
    assert_eq!(
        answered.one(5 * INTERVAL_MS),
        Some((2, 4 * INTERVAL_MS)),
        "a slow stretch is one line with its real length"
    );
}
