//! Exercise real nested packets without a device, including the point where an indirect
//! draw has already changed registers but does not call the renderer.
use os::{GuestAccess, RegistryError};

use crate::constants::opcodes::*;
use crate::model::Dispatch;
use crate::services::measured::{dispatch_cost, submit, take_measures};
use crate::{Draw, Error, Executor, Flush, Registers, Renderer};

const BASE: u64 = 0x1000;
const INNER: u64 = 0x2000;

struct Memory(Vec<u32>);

impl GuestAccess for Memory {
    fn read(&self, at: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let words = match at {
            BASE => &[5, 1, 0, 0, 0][..],
            0x1020 => &[0, 1, 7, 0],
            0x1040 => &[5, 0, 0, 8, 0],
            INNER => &self.0,
            _ => return Err(RegistryError::new("test", "read", "range")),
        };
        for (out, word) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(words) {
            out.copy_from_slice(&word.to_le_bytes());
        }
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Err(RegistryError::new("test", "write", "unexpected"))
    }
}

#[derive(Default, Debug, PartialEq)]
struct Recorder {
    draws: Vec<u32>,
    groups: Vec<[u32; 3]>,
}

impl Renderer for Recorder {
    fn draw(&mut self, _: &Registers, draw: &Draw, _: &dyn GuestAccess) -> Result<(), Error> {
        self.draws.push(draw.count);
        Ok(())
    }

    fn dispatch(
        &mut self,
        _: &Registers,
        dispatch: &Dispatch,
        _: &dyn GuestAccess,
    ) -> Result<(), Error> {
        self.groups.push(dispatch.groups);
        if dispatch.groups[0] == 9 {
            return Err(Error::Unsupported("fixture dispatch".into()));
        }
        Ok(())
    }

    fn finish(&mut self, _: Flush) -> Result<(), Error> {
        Ok(())
    }
}

fn packet(opcode: u8, body: &[u32]) -> Vec<u32> {
    let header = 3 << 30 | (body.len() as u32 - 1) << 16 | u32::from(opcode) << 8;
    [&[header], body].concat()
}

fn run(enabled: bool) -> (Recorder, Vec<String>, Vec<String>) {
    let _mode = dispatch_cost::tests::mode(enabled);
    let nested = [
        packet(DRAW_INDIRECT, &[0, 0, 0, 0]),
        packet(DRAW_INDEX_INDIRECT, &[0, 0, 0, 0]),
        packet(DRAW_INDIRECT, &[32, 0x4c, 0, 0]),
        packet(DRAW_INDEX_INDIRECT, &[64, 0x4d, 0, 0]),
        packet(DISPATCH_DIRECT, &[0, 1, 1, 1]),
    ]
    .concat();
    let commands = [
        packet(DRAW_INDEX_AUTO, &[3, 2]),
        packet(DRAW_INDEX_2, &[4, 0x3000, 0, 4, 0]),
        packet(DRAW_INDEX_OFFSET_2, &[6, 0, 6, 0]),
        packet(SET_BASE, &[1, BASE as u32, 0]),
        packet(INDIRECT_BUFFER, &[INNER as u32, 0, nested.len() as u32]),
        packet(DISPATCH_DIRECT, &[2, 3, 4, 1]),
    ]
    .concat();
    let memory = Memory(nested);
    let mut executor = Executor::new().unwrap();
    let mut recorder = Recorder::default();
    {
        let _submit = submit();
        executor.run(&commands, &memory, &mut recorder).unwrap();
    }
    assert_eq!(executor.registers().get(0x2c4c), 7);
    assert_eq!(executor.registers().get(0x2c4d), 8);
    let mut errors = Vec::new();
    for words in [
        packet(DRAW_INDIRECT, &[128, 0, 0, 0]),
        packet(DRAW_INDEX_INDIRECT, &[64, 0, 0, 0]),
        packet(DISPATCH_DIRECT, &[9, 3, 4, 1]),
        packet(DISPATCH_DIRECT, &[1, 2]),
    ] {
        let _submit = submit();
        let err = executor.run(&words, &memory, &mut recorder).unwrap_err();
        errors.push(err.to_string());
    }
    (recorder, errors, take_measures())
}

#[test]
fn same_returns_and_registers_with_and_without_costs() {
    let (before, failures, original) = run(false);
    let (after, errors, lines) = run(true);
    assert_eq!(before, after);
    assert_eq!(errors, failures);
    assert_eq!(after.draws, [3, 4, 6, 5, 5]);
    assert_eq!(after.groups, [[0, 1, 1], [2, 3, 4], [9, 3, 4]]);
    assert!(errors[2].contains("fixture dispatch"));
    assert!(errors[3].contains("fewer than"));
    assert!(!original.iter().any(|s| s.starts_with("dispatch-cost")));
    for set in [&original, &lines] {
        let old = set.iter().find(|s| s.starts_with("timers,")).unwrap();
        assert!(old.contains(" 3 draw packets "));
        assert!(old.contains(" 4 dispatches "));
    }
    let has = |part: &str| lines.iter().any(|s| s.contains(part));
    assert!(has("submits=5 legacy_draws=3 legacy_dispatches=4"));
    for name in ["DRAW_INDEX_AUTO", "DRAW_INDEX_2", "DRAW_INDEX_OFFSET_2"] {
        assert!(has(&format!(
            "{name} ok_including_skip=1 zero_skip=0 error=0"
        )));
    }
    for name in ["DRAW_INDIRECT", "DRAW_INDEX_INDIRECT"] {
        assert!(has(&format!(
            "{name} ok_including_skip=2 zero_skip=1 error=1"
        )));
    }
    assert!(has(
        "DISPATCH_DIRECT ok_including_skip=2 zero_skip=0 error=2"
    ));
    assert!(has(
        "path=Unknown program=missing ok=2 error=2 zero_dims=1 short=1"
    ));
}
