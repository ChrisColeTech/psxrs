//! A long event-flag wait is said with its flag and the timeout left; afterwards a set of that
//! flag is said with who set it, and a short wait or another flag's set says nothing.

use std::time::Duration;

use os::{Args, RegistryError, Value};

use super::line;

/// Arguments whose timeout word (at 0x2000) holds 0x1234.
struct Call([u64; 5]);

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
        if address != 0x2000 || bytes.len() != 4 {
            return Err(RegistryError::new("test", "read", "elsewhere"));
        }
        bytes.copy_from_slice(&0x1234u32.to_le_bytes());
        Ok(())
    }
}

#[test]
fn a_long_wait_then_the_sets_of_its_flag_are_said() {
    let answer = Ok(Value::Integer(0x8002_003c));
    let wait = |flag, took| {
        let args = Call([flag, 0x3, 0x21, 0, 0x2000]);
        line(
            ("libkernel", "JTvBflhYazQ"),
            (18, 0x148ae6ef4),
            &args,
            &answer,
            took,
        )
    };
    let set = |flag| {
        let args = Call([flag, 0x2, 0, 0, 0]);
        line(
            ("libkernel", "IOnSvHzqu6A"),
            (1, 0x1400),
            &args,
            &Ok(Value::Integer(0)),
            Duration::ZERO,
        )
    };
    assert_eq!(set(0x77), None, "not watched yet");
    assert_eq!(wait(0x77, Duration::from_millis(5)), None, "a short wait");
    assert_eq!(
        wait(0x77, Duration::from_millis(1500)).as_deref(),
        Some(
            "thread=18 event flag 0x77 waited 1500 ms from 0x148ae6ef4: pattern 0x3 mode 0x21, \
             timeout left 4660 us -> 0x8002003c"
        )
    );
    assert_eq!(
        set(0x77).as_deref(),
        Some("thread=1 event flag 0x77 set 0x2 from 0x1400")
    );
    assert_eq!(set(0x78), None, "another flag");
}
