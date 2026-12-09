#![allow(clippy::expect_used)]

use std::sync::Mutex;

use gpu::{Draw, Error, Executor, Flush, Indices, Registers, Renderer};
use os::{GraphicsEvent, GuestAccess, RegistryError};

/// Guest memory from address 0x1000.
struct Memory(Mutex<Vec<u8>>);

impl Memory {
    fn new() -> Self {
        Self(Mutex::new(vec![0; 0x400]))
    }

    fn word(&self, address: u64) -> u32 {
        let mut bytes = [0u8; 4];
        self.read(address, &mut bytes).expect("word");
        u32::from_le_bytes(bytes)
    }
}

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let memory = self.0.lock().expect("memory");
        let start = (address - 0x1000) as usize;
        let source = memory.get(start..start + bytes.len());
        bytes.copy_from_slice(source.ok_or_else(|| RegistryError::new("test", "read", "range"))?);
        Ok(())
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let mut memory = self.0.lock().expect("memory");
        let start = (address - 0x1000) as usize;
        let target = memory.get_mut(start..start + bytes.len());
        target
            .ok_or_else(|| RegistryError::new("test", "write", "range"))?
            .copy_from_slice(bytes);
        Ok(())
    }
}

/// Records each draw with one context register as it stood.
#[derive(Default)]
struct Recorder(Vec<(Draw, u32)>);

impl Renderer for Recorder {
    fn draw(
        &mut self,
        registers: &Registers,
        draw: &Draw,
        _: &dyn GuestAccess,
    ) -> Result<(), Error> {
        self.0.push((*draw, registers.get(0xa202)));
        Ok(())
    }

    fn finish(&mut self, _: Flush) -> Result<(), Error> {
        Ok(())
    }
}

fn operation(opcode: u8, body: &[u32]) -> Vec<u32> {
    let header = 3 << 30 | (body.len() as u32 - 1) << 16 | u32::from(opcode) << 8;
    [&[header], body].concat()
}

fn run(executor: &mut Executor, packets: &[Vec<u32>], memory: &Memory) -> Result<Recorder, Error> {
    let mut recorder = Recorder::default();
    executor.run(&packets.concat(), memory, &mut recorder)?;
    Ok(recorder)
}

/// Register sets land in the register file, a clear-state resets the context block only, and
/// each draw packet reaches the renderer with the index state the packets before it set.
#[test]
fn draws_carry_the_index_state_and_see_the_registers() {
    let memory = Memory::new();
    let mut executor = Executor::new().expect("executor");
    assert_eq!(executor.registers().get(0xa317), 0x10, "a context default");
    let packets = [
        operation(0x69, &[0x202, 0xcc_0010]),
        operation(0x76, &[0x48, 0x1234, 0]),
        operation(0x2a, &[1]),
        operation(0x2f, &[3]),
        operation(0x27, &[36, 0x2000, 2, 36, 0]),
        operation(0x35, &[12, 6, 12, 0]),
        operation(0x12, &[0]),
        operation(0x2a, &[0]),
        operation(0x2f, &[0]),
        operation(0x2d, &[3, 2]),
    ];
    let recorder = run(&mut executor, &packets, &memory).expect("run");
    let buffer = |first| Indices::Buffer {
        address: 0x2_0000_2000,
        wide: true,
        first,
    };
    let draw = |indices, count, instances| Draw {
        indices,
        count,
        instances,
    };
    assert_eq!(
        recorder.0,
        [
            (draw(buffer(0), 36, 3), 0xcc_0010),
            (draw(buffer(6), 12, 3), 0xcc_0010),
            (draw(Indices::Generated, 3, 1), 0),
        ]
    );
    assert_eq!(
        executor.registers().get(0x2c48),
        0x1234,
        "shader registers stay"
    );
    assert_eq!(
        executor.registers().get(0xa2f9),
        5,
        "the context is back at its defaults"
    );
}

/// Data writes, both fences and a wait act on guest memory; an end-of-pipe interrupt is
/// reported once.
#[test]
fn fences_and_writes_reach_guest_memory() {
    let memory = Memory::new();
    let mut executor = Executor::new().expect("executor");
    let packets = [
        operation(0x37, &[0x500, 0x1010, 0, 0xaaaa, 0xbbbb]),
        operation(0x3c, &[0x13, 0x1010, 0, 0xaaaa, 0xffff_ffff, 10]),
        // end of pipe: 64-bit data, interrupt when the write is confirmed
        operation(0x47, &[0x504, 0x1020, 2 << 29 | 2 << 24, 0x1111, 0x2222]),
        // end of pipe: no data, no interrupt
        operation(0x47, &[0x504, 0x1030, 0, 0x3333, 0]),
        operation(0x48, &[0x2f, 0x1040, 2 << 29, 0x77]),
        operation(0x46, &[0x16 | 7 << 8]),
        operation(0x3f, &[0x1100, 0, 5]),
    ];
    memory
        .write(0x1100, &words(&operation(0x37, &[0x500, 0x1050, 0, 0x99])))
        .expect("indirect");
    run(&mut executor, &packets, &memory).expect("run");
    assert_eq!((memory.word(0x1010), memory.word(0x1014)), (0xaaaa, 0xbbbb));
    assert_eq!((memory.word(0x1020), memory.word(0x1024)), (0x1111, 0x2222));
    assert_eq!(memory.word(0x1030), 0);
    assert_eq!(memory.word(0x1040), 0x77);
    assert_eq!(memory.word(0x1050), 0x99, "the indirect buffer ran");
    let event = GraphicsEvent::EndOfPipe { ident: 0x40 };
    assert_eq!(executor.take_events(), [event]);
    assert!(executor.take_events().is_empty());
}

/// `SET_BASE` and the indirect draws: the arguments come from guest memory, the base vertex
/// and first instance go to the stage's user-data SGPRs, and the draw reaches the renderer.
#[test]
fn indirect_draws_read_their_arguments_and_write_the_base_vertex() {
    let memory = Memory::new();
    let mut executor = Executor::new().expect("executor");
    memory.write(0x1000, &words(&[6, 2, 5, 3])).expect("args");
    let packets = [
        operation(0x11, &[1, 0x1000, 0]),
        operation(0x24, &[0, 0x4c, 0x4d, 0]),
    ];
    let recorder = run(&mut executor, &packets, &memory).expect("run");
    let generated = Draw {
        indices: Indices::Generated,
        count: 6,
        instances: 2,
    };
    assert_eq!(recorder.0, [(generated, 0)]);
    assert_eq!(executor.registers().get(0x2c4c), 5, "the base vertex");
    assert_eq!(executor.registers().get(0x2c4d), 3, "the first instance");

    // An indexed draw's arguments name its first index and base vertex.
    memory
        .write(0x1000, &words(&[9, 1, 4, 7, 0]))
        .expect("args");
    let packets = [
        operation(0x2a, &[0]),
        operation(0x26, &[0x3000, 0x2]),
        operation(0x11, &[1, 0x1000, 0]),
        operation(0x25, &[0, 0x4c, 0x4d, 0]),
    ];
    let recorder = run(&mut executor, &packets, &memory).expect("run");
    let buffer = Indices::Buffer {
        address: 0x2_0000_3000,
        wide: false,
        first: 4,
    };
    let indexed = Draw {
        indices: buffer,
        count: 9,
        instances: 1,
    };
    assert_eq!(recorder.0, [(indexed, 0)]);
    assert_eq!(executor.registers().get(0x2c4c), 7, "the base vertex");

    // No instances draws nothing.
    memory.write(0x1000, &words(&[0, 3, 0, 0])).expect("args");
    let packets = [
        operation(0x11, &[1, 0x1000, 0]),
        operation(0x24, &[0, 0, 0, 0]),
    ];
    let recorder = run(&mut executor, &packets, &memory).expect("run");
    assert!(recorder.0.is_empty());
}

fn words(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// What is not executed stops the run with the packet's name and word offset.
#[test]
fn unexecuted_packets_stop_by_name_and_offset() {
    let memory = Memory::new();
    let mut executor = Executor::new().expect("executor");
    let stop = |executor: &mut Executor, packet: Vec<u32>| {
        let packets = [operation(0x10, &[0, 0]), packet];
        let error = run(executor, &packets, &memory)
            .map(|_| ())
            .expect_err("stop");
        error.to_string()
    };
    let text = stop(&mut executor, operation(0x15, &[1, 1, 1, 1]));
    assert_eq!(
        text,
        "PM4 packet at word 3: not supported yet: a compute dispatch"
    );
    let text = stop(&mut executor, operation(0x46, &[0x15 | 1 << 8, 0x1000, 0]));
    assert!(text.contains("word 3: event 21 samples counters"), "{text}");
    let text = stop(&mut executor, operation(0x37, &[0x100, 0x1000, 0, 1]));
    assert!(text.contains("a data write with control 0x100"), "{text}");
    let text = stop(&mut executor, operation(0x2a, &[2]));
    assert!(text.contains("index type word 0x2"), "{text}");
    let mut predicated = operation(0x2d, &[3, 2]);
    predicated[0] |= 1;
    assert!(stop(&mut executor, predicated).contains("a predicated draw"));
    // a wait on a register that does not hold the value cannot be met
    let text = stop(&mut executor, operation(0x3c, &[3, 0xa202, 0, 1, 1, 10]));
    assert!(text.contains("was not met"), "{text}");
}
