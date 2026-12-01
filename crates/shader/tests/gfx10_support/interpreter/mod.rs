//! Runs a decoded gfx10 program for one lane of a 64-lane wave whose other lanes are off. It
//! was written from AMD's ISA text and shares nothing with the translator: masks are 64-bit
//! registers, a vertex program's primitive prologue is run, and 16-bit exports stay packed.

mod buffer;
mod float;
mod formatted;
mod scalar;
mod vector;

pub use float::{flushed, half_to_float, half_toward_zero, normalized, unary};
pub use formatted::layout;

use std::collections::{BTreeMap, BTreeSet};

use shader::DispatchEntry;
use shader::gfx10::{Control, ExportTarget, Instruction, Operand, Register};

use super::world::World;

/// Scalar register numbers outside the plain ones.
const VCC: usize = 106;
const M0: usize = 124;
const EXEC: usize = 126;
const STEPS: usize = 100_000;

pub struct Export {
    pub target: ExportTarget,
    pub enable: u8,
    pub compressed: bool,
    pub registers: [u32; 4],
}

pub struct Machine<'a> {
    pub world: &'a World,
    pub scalar: [u32; 128],
    pub vector: [u32; 256],
    pub scc: bool,
    /// Flush 32-bit denormals, as the hardware does in the programs' float mode. The IR has
    /// no such mode, so comparisons with it leave this off.
    pub flush: bool,
    /// What the lane exported while it was on. A lane that is off at an export with the
    /// valid mask is a discarded pixel.
    pub exports: Vec<Export>,
    pub discarded: bool,
    /// The bytes the lane stored, by address.
    pub writes: BTreeMap<u64, u8>,
    /// What a load of dwords has read and not yet written to its registers.
    loaded: Vec<(usize, u32)>,
    /// The offsets of the instructions met while the lane was on.
    pub met: BTreeSet<usize>,
}

impl<'a> Machine<'a> {
    fn new(world: &'a World, first_user: usize) -> Self {
        let mut machine = Self {
            world,
            scalar: [0xdead_beef; 128],
            vector: [0xdead_beef; 256],
            scc: false,
            flush: false,
            exports: Vec::new(),
            discarded: false,
            writes: BTreeMap::new(),
            loaded: Vec::new(),
            met: BTreeSet::new(),
        };
        let user = first_user..first_user + world.user_data.len();
        machine.scalar[user].copy_from_slice(&world.user_data);
        machine.set_wide(EXEC, 1);
        machine
    }

    /// A pixel program's start: each enabled input, in the hardware's order.
    pub fn pixel(world: &'a World, enable: u32) -> Self {
        let mut machine = Self::new(world, 0);
        let mut next = 0;
        let mut load = |values: &[f32]| {
            for value in values {
                machine.vector[next] = value.to_bits();
                next += 1;
            }
        };
        assert_eq!(enable & !0xf02, 0, "inputs 0x{enable:x}");
        if enable & 2 != 0 {
            load(&world.weights);
        }
        for (axis, value) in world.position.iter().enumerate() {
            if enable >> (8 + axis) & 1 != 0 {
                load(&[*value]);
            }
        }
        machine
    }

    /// A vertex program's start: one vertex and one primitive in the wave.
    pub fn vertex(world: &'a World) -> Self {
        let mut machine = Self::new(world, 8);
        machine.scalar[3] = 0x0101;
        machine.vector[5] = world.vertex;
        machine.vector[8] = world.instance;
        machine
    }

    /// A compute program's start: its group's numbers after the user data, and its own.
    pub fn compute(world: &'a World, entry: &DispatchEntry) -> Self {
        let mut machine = Self::new(world, 0);
        let loaded = (0..3).filter(|axis| entry.group_ids[*axis]);
        for (register, axis) in (world.user_data.len()..).zip(loaded) {
            machine.scalar[register] = world.group[axis];
        }
        let threads = usize::from(entry.thread_ids);
        machine.vector[..threads].copy_from_slice(&world.thread[..threads]);
        machine
    }

    fn wide(&self, number: usize) -> u64 {
        u64::from(self.scalar[number + 1]) << 32 | u64::from(self.scalar[number])
    }

    fn set_wide(&mut self, number: usize, value: u64) {
        self.scalar[number] = value as u32;
        self.scalar[number + 1] = (value >> 32) as u32;
    }

    fn on(&self) -> bool {
        self.wide(EXEC) & 1 != 0
    }

    /// A scalar register's number.
    fn number(register: Register) -> usize {
        match register {
            Register::Sgpr(number) => usize::from(number),
            Register::VccLo => VCC,
            Register::VccHi => VCC + 1,
            Register::M0 => M0,
            Register::ExecLo => EXEC,
            Register::ExecHi => EXEC + 1,
            other => panic!("{other:?} is not a scalar register"),
        }
    }

    /// One dword of an operand, without its modifiers.
    fn word(&self, operand: &Operand) -> u32 {
        match operand.register {
            Register::Vgpr(number) => self.vector[usize::from(number)],
            Register::Null => 0,
            Register::Integer(value) => i32::from(value) as u32,
            Register::Float(bits) | Register::Literal(bits) => bits,
            Register::Scc => u32::from(self.scc),
            register => self.scalar[Self::number(register)],
        }
    }

    /// Two dwords of an operand. An inline integer is extended by its sign.
    fn long(&self, operand: &Operand) -> u64 {
        match operand.register {
            Register::Integer(value) => i64::from(value) as u64,
            Register::Null => 0,
            register => self.wide(Self::number(register)),
        }
    }

    fn export(&mut self, instruction: &Instruction) {
        let Control::Export {
            target,
            enable,
            compressed,
            valid_mask,
            ..
        } = instruction.control
        else {
            panic!("{instruction:?}");
        };
        if !self.on() {
            self.discarded |= valid_mask;
            return;
        }
        let mut registers = [0; 4];
        for (register, source) in registers.iter_mut().zip(&instruction.sources) {
            *register = self.word(source);
        }
        self.exports.push(Export {
            target,
            enable,
            compressed,
            registers,
        });
    }

    /// Runs to `s_endpgm`.
    pub fn run(&mut self, program: &[Instruction]) {
        let mut at = 0;
        for _ in 0..STEPS {
            let instruction = &program[at];
            at += 1;
            let name = instruction.mnemonic();
            if self.on() {
                self.met.insert(instruction.offset);
            }
            match name {
                "s_endpgm" => return,
                "s_nop" | "s_waitcnt" | "s_inst_prefetch" | "s_sendmsg" => {}
                "exp" => self.export(instruction),
                "buffer_load_format_x" => self.formatted_load(instruction, 1),
                "buffer_load_format_xy" => self.formatted_load(instruction, 2),
                "buffer_load_format_xyz" => self.formatted_load(instruction, 3),
                "buffer_load_format_xyzw" => self.formatted_load(instruction, 4),
                "buffer_store_format_x" => self.formatted_store(instruction, 1),
                "buffer_store_format_xy" => self.formatted_store(instruction, 2),
                "buffer_store_format_xyzw" => self.formatted_store(instruction, 4),
                "buffer_load_dword" => self.buffer_dwords(instruction, 1, false),
                "buffer_load_dwordx4" => self.buffer_dwords(instruction, 4, false),
                "buffer_store_dwordx4" => self.buffer_dwords(instruction, 4, true),
                _ if name.starts_with("s_branch") || name.starts_with("s_cbranch") => {
                    let taken = match name {
                        "s_branch" => true,
                        "s_cbranch_scc0" => !self.scc,
                        "s_cbranch_scc1" => self.scc,
                        "s_cbranch_vccz" => self.wide(VCC) == 0,
                        "s_cbranch_execz" => self.wide(EXEC) == 0,
                        other => panic!("{other}"),
                    };
                    let Control::Immediate(distance) = instruction.control else {
                        panic!("{instruction:?}");
                    };
                    let next = instruction.offset as i64 + 4;
                    let target = next + i64::from(distance as i16) * 4;
                    let found = |other: &Instruction| other.offset as i64 == target;
                    if taken {
                        at = program.iter().position(found).expect("a branch target");
                    }
                }
                _ if name.starts_with("s_") => self.scalar_operation(instruction),
                _ => self.vector_operation(instruction),
            }
        }
        panic!("the program did not end");
    }
}
