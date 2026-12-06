//! Runs a decoded gfx10 program for all 64 lanes of a wave at once, as the ISA text has it:
//! one set of scalar registers, 64-bit masks, branches on whole masks, and vector writes only
//! in the lanes that are on. It has the operations of the lane shapes, and shares nothing
//! with the translator or with the one-lane interpreter.

#[path = "wave_lanes.rs"]
mod lanes;
#[path = "wave_shared.rs"]
mod shared;

use std::collections::BTreeMap;

use shader::gfx10::{Control, Instruction, Operand, Register};

pub const LANES: usize = 64;
const VCC: usize = 106;
const M0: usize = 124;
const EXEC: usize = 126;
const STEPS: usize = 10_000;

pub struct Wave {
    scalar: [u32; 128],
    vector: Vec<[u32; LANES]>,
    scc: bool,
    /// The group's shared memory, by byte (`wave_shared.rs`).
    pub shared: Vec<u8>,
    /// What `buffer_store_dword ... offen` stored, by its byte offset in the buffer.
    pub stored: BTreeMap<u32, u32>,
}

fn scalar_number(register: Register) -> usize {
    match register {
        Register::Sgpr(number) => usize::from(number),
        Register::VccLo => VCC,
        Register::M0 => M0,
        Register::ExecLo => EXEC,
        Register::ExecHi => EXEC + 1,
        other => panic!("{other:?}"),
    }
}

impl Wave {
    /// Every lane is on, and v0 is the lane's number.
    pub fn new(user_data: &[u32]) -> Self {
        let mut wave = Self {
            scalar: [0xdead_beef; 128],
            vector: vec![[0xdead_beef; LANES]; 256],
            scc: false,
            shared: Vec::new(),
            stored: BTreeMap::new(),
        };
        wave.scalar[..user_data.len()].copy_from_slice(user_data);
        wave.vector[0] = std::array::from_fn(|lane| lane as u32);
        wave.set_mask(EXEC, u64::MAX);
        wave
    }

    pub fn register(&self, number: usize) -> [u32; LANES] {
        self.vector[number]
    }

    fn mask(&self, number: usize) -> u64 {
        u64::from(self.scalar[number + 1]) << 32 | u64::from(self.scalar[number])
    }

    fn set_mask(&mut self, number: usize, mask: u64) {
        self.scalar[number] = mask as u32;
        self.scalar[number + 1] = (mask >> 32) as u32;
    }

    fn wide(&self, operand: &Operand) -> u64 {
        match operand.register {
            Register::Integer(value) => i64::from(value) as u64,
            register => self.mask(scalar_number(register)),
        }
    }

    fn word(&self, operand: &Operand, lane: usize) -> u32 {
        match operand.register {
            Register::Vgpr(number) => self.vector[usize::from(number)][lane],
            Register::Integer(value) => i32::from(value) as u32,
            Register::Literal(value) => value,
            register => self.scalar[scalar_number(register)],
        }
    }

    fn scalar_operation(&mut self, instruction: &Instruction) {
        let sources = &instruction.sources;
        let destination = instruction.destination.expect("a destination").register;
        let number = scalar_number(destination);
        let exec = self.mask(EXEC);
        let result = match instruction.mnemonic() {
            "s_mov_b32" => {
                self.scalar[number] = self.word(&sources[0], 0);
                return;
            }
            "s_mov_b64" => {
                let mask = self.wide(&sources[0]);
                return self.set_mask(number, mask);
            }
            "s_and_saveexec_b64" => {
                let mask = self.wide(&sources[0]) & exec;
                self.set_mask(number, exec);
                self.set_mask(EXEC, mask);
                self.scc = mask != 0;
                return;
            }
            "s_andn2_b64" => self.wide(&sources[0]) & !self.wide(&sources[1]),
            other => panic!("{other}"),
        };
        self.set_mask(number, result);
        self.scc = result != 0;
    }

    fn vector_operation(&mut self, instruction: &Instruction) {
        let sources = &instruction.sources;
        let exec = self.mask(EXEC);
        let name = instruction.mnemonic();
        let on = |lane: usize| exec >> lane & 1 == 1;
        // One lane, whatever EXEC is: the lane number's low six bits.
        if name == "v_readlane_b32" || name == "v_writelane_b32" {
            let lane = self.word(&sources[1], 0) as usize % LANES;
            let destination = instruction.destination.expect("a destination").register;
            match (name, destination) {
                ("v_writelane_b32", Register::Vgpr(number)) => {
                    self.vector[usize::from(number)][lane] = self.word(&sources[0], 0);
                }
                _ => self.scalar[scalar_number(destination)] = self.word(&sources[0], lane),
            }
            return;
        }
        if name.starts_with("v_permlane") {
            return self.permlane(instruction);
        }
        if name == "v_readfirstlane_b32" {
            let lane = (0..LANES).find(|lane| on(*lane)).unwrap_or(0);
            let destination = instruction.destination.expect("a destination").register;
            self.scalar[scalar_number(destination)] = self.word(&sources[0], lane);
            return;
        }
        let values: [[u32; 3]; LANES] = std::array::from_fn(|lane| {
            let mut words = [0; 3];
            for (word, source) in words.iter_mut().zip(sources) {
                *word = self.word(source, lane);
            }
            words
        });
        let (values, writes) = self.dpp(instruction, values);
        if name.starts_with("v_cmp") {
            let holds = |[a, b, _]: [u32; 3]| match name {
                "v_cmp_eq_u32" | "v_cmpx_eq_u32" => a == b,
                "v_cmp_ne_u32" => a != b,
                "v_cmp_gt_u32" | "v_cmpx_gt_u32" => a > b,
                other => panic!("{other}"),
            };
            let lanes = (0..LANES).filter(|lane| on(*lane) && holds(values[*lane]));
            let mask = lanes.fold(0, |mask, lane| mask | 1 << lane);
            // `v_cmpx_*` names no register here, because it writes EXEC alone.
            let destination = instruction.destination.as_ref();
            let number = destination.map_or(EXEC, |operand| scalar_number(operand.register));
            return self.set_mask(number, mask);
        }
        let Register::Vgpr(number) = instruction.destination.expect("a result").register else {
            panic!("{instruction:?}");
        };
        let mask = sources.get(2).filter(|_| name == "v_cndmask_b32");
        let picks = mask.map_or(0, |mask| self.wide(mask));
        for lane in (0..LANES).filter(|lane| on(*lane) && writes[*lane]) {
            let [a, b, c] = values[lane];
            self.vector[usize::from(number)][lane] = match name {
                "v_mov_b32" => a,
                "v_cndmask_b32" if picks >> lane & 1 == 1 => b,
                "v_cndmask_b32" => a,
                "v_add_nc_u32" => a.wrapping_add(b),
                "v_and_b32" => a & b,
                "v_or_b32" => a | b,
                "v_max_u32" => a.max(b),
                "v_min_u32" => a.min(b),
                "v_lshlrev_b32" => b << (a & 31),
                "v_lshl_add_u32" => (a << (b & 31)).wrapping_add(c),
                "v_mul_u32_u24" => (a & 0xff_ffff).wrapping_mul(b & 0xff_ffff),
                "v_bfe_u32" => a >> (b & 31) & ((1 << (c & 31)) - 1),
                other => panic!("{other}"),
            };
        }
    }

    /// Runs the instructions until the end of the list.
    pub fn run(&mut self, program: &[Instruction]) {
        let mut at = 0;
        for _ in 0..STEPS {
            let Some(instruction) = program.get(at) else {
                return;
            };
            at += 1;
            let taken = match instruction.mnemonic() {
                "s_branch" => true,
                "s_cbranch_execz" => self.mask(EXEC) == 0,
                "s_cbranch_vccz" => self.mask(VCC) == 0,
                // One wave is the whole group, and its lanes run each instruction together.
                "s_barrier" | "s_waitcnt" | "s_nop" => continue,
                "s_endpgm" => return,
                "ds_bpermute_b32" => {
                    self.backward_permute(instruction);
                    continue;
                }
                name if name.starts_with("ds_") => {
                    self.data_share(instruction);
                    continue;
                }
                "buffer_store_dword" => {
                    self.buffer_store(instruction);
                    continue;
                }
                name if name.starts_with("s_") => {
                    self.scalar_operation(instruction);
                    continue;
                }
                _ => {
                    self.vector_operation(instruction);
                    continue;
                }
            };
            let Control::Immediate(distance) = instruction.control else {
                panic!("{instruction:?}");
            };
            if taken {
                let target = instruction.offset as i64 + 4 + i64::from(distance as i16) * 4;
                let found = |other: &Instruction| other.offset as i64 >= target;
                at = program.iter().position(found).unwrap_or(program.len());
            }
        }
        panic!("the program did not end");
    }
}
