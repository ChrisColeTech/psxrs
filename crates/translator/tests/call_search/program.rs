//! One module's lifted instructions, where its functions start, and which can return.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use iced_x86::{Decoder, DecoderOptions, FlowControl, Instruction, OpKind, Register};
use loader::model::{ElfImage, LiftModule};

/// Imports that do not return: `_exit`, `__stack_chk_fail`, `exit`, `abort`, `__cxa_throw`,
/// `__cxa_rethrow`, `_Unwind_Resume`, `std::terminate`, `_Xlength_error`, `_Xout_of_range`,
/// `__cxa_pure_virtual`, `longjmp`, `_longjmp` and `siglongjmp`.
#[rustfmt::skip]
const NEVER_RETURN: [&str; 14] = [
    "6Z83sYWFlA8", "Ou3iL1abvng", "uMei1W9uyNo", "L1SBTkC+Cvw", "vkuuLfhnSZI", "ZL9FV4mJXxo",
    "f1zwJ3jAI2k", "qYhnoevd9bI", "tQIo+GIPklo", "ozMAr28BwSY", "zr094EQ39Ww", "lKEN2IebgJ0",
    "+F+9hhi6k9Q", "pebqbE5ws8s",
];

#[derive(Default)]
pub struct Code {
    pub instructions: Vec<Instruction>,
    /// Where the lifted functions start.
    pub roots: BTreeSet<u64>,
    /// The roots something can call, and not only jump to.
    pub entries: BTreeSet<u64>,
    /// Every place a jump goes.
    pub labels: HashSet<u64>,
    pub tables: HashMap<u64, Vec<u64>>,
    pub imports: HashMap<u64, String>,
    pub never_return: HashSet<u64>,
    /// How far a function's `ret imm16` moves `rsp` beyond the return address.
    pub popped: HashMap<u64, i64>,
}

/// Where control goes after an instruction.
pub enum Next {
    Fall,
    Jump(u64),
    Either(u64),
    Table(Vec<u64>),
    Call(Option<u64>),
    Return,
    /// An indirect jump without a proven table; the slot it reads, when that is fixed.
    Indirect(Option<u64>),
    Stop,
}

impl Code {
    pub fn new(
        instructions: impl IntoIterator<Item = Instruction>,
        roots: BTreeSet<u64>,
        tables: HashMap<u64, Vec<u64>>,
    ) -> Self {
        let mut instructions: Vec<_> = instructions.into_iter().collect();
        instructions.sort_by_key(Instruction::ip);
        instructions.dedup_by_key(|i| i.ip());
        let mut code = Self {
            instructions,
            roots,
            tables,
            ..Self::default()
        };
        for i in &code.instructions {
            match code.next(i) {
                Next::Jump(to) | Next::Either(to) => drop(code.labels.insert(to)),
                Next::Table(targets) => code.labels.extend(targets),
                Next::Call(Some(to)) if to != i.next_ip() => drop(code.entries.insert(to)),
                Next::Return if i.op_count() == 1 => {
                    if let Some(root) = code.roots.range(..=i.ip()).next_back() {
                        code.popped.insert(*root, i64::from(i.immediate16()));
                    }
                }
                _ => {}
            }
        }
        code.entries.retain(|entry| code.roots.contains(entry));
        code
    }

    /// The proven functions and the demand roots in code; those in data are only counted.
    /// A demand function that is only a jump's target is searched from that jump.
    pub fn of_module(module: &LiftModule, image: &ElfImage, data: &[u8]) -> (Self, usize) {
        let in_code = module.dynamic_functions.iter().filter(|f| f.in_code);
        let functions: Vec<_> = module.functions.iter().chain(in_code).collect();
        let decoded = functions.iter().flat_map(|f| &f.instructions).map(|raw| {
            Decoder::with_ip(64, &raw.bytes, raw.address, DecoderOptions::NONE).decode()
        });
        let roots = functions.iter().map(|f| f.start).collect();
        let tables = functions.iter().flat_map(|f| &f.tables);
        let tables = tables.map(|t| (t.jump, t.targets.clone())).collect();
        let mut code = Self::new(decoded, roots, tables);
        let slots = module.imports.iter();
        code.imports = slots.map(|i| (i.slot, i.nid.clone())).collect();
        let mut given = loader::analysis::demand::roots(&module.sha256);
        given.push(module.entry);
        given.extend(loader::analysis::roots::legacy_init_roots(image, data));
        given.extend(loader::analysis::roots::strong(image));
        given.extend(loader::analysis::roots::relocated_code_roots(image));
        let taken = code.instructions.iter();
        given.extend(
            taken
                .filter(|i| i.is_ip_rel_memory_operand() && !i.is_jmp_near_indirect())
                .map(Instruction::ip_rel_memory_address),
        );
        given.retain(|address| code.roots.contains(address));
        code.entries.extend(given);
        code.find_never_return();
        let data = module.dynamic_functions.iter().filter(|f| !f.in_code);
        (code, data.count())
    }

    pub fn index(&self, ip: u64) -> Option<usize> {
        self.instructions
            .binary_search_by_key(&ip, Instruction::ip)
            .ok()
    }

    pub fn next(&self, i: &Instruction) -> Next {
        match i.flow_control() {
            FlowControl::ConditionalBranch => Next::Either(i.near_branch_target()),
            FlowControl::UnconditionalBranch => Next::Jump(i.near_branch_target()),
            FlowControl::IndirectBranch => match self.tables.get(&i.ip()) {
                Some(targets) => Next::Table(targets.clone()),
                None => Next::Indirect(
                    i.is_ip_rel_memory_operand()
                        .then(|| i.ip_rel_memory_address()),
                ),
            },
            FlowControl::Call if i.is_call_near() => Next::Call(Some(i.near_branch_target())),
            FlowControl::IndirectCall => Next::Call(None),
            FlowControl::Return => Next::Return,
            // The other calls are system calls. The lift stops at one, but its code goes on.
            FlowControl::Next | FlowControl::XbeginXabortXend | FlowControl::Call => Next::Fall,
            _ => Next::Stop,
        }
    }

    pub fn returns_from(&self, i: &Instruction, target: Option<u64>) -> bool {
        let slot = (target.is_none() && i.is_ip_rel_memory_operand())
            .then(|| i.ip_rel_memory_address())
            .and_then(|slot| self.imports.get(&slot));
        slot.is_none_or(|nid| !NEVER_RETURN.contains(&nid.as_str()))
            && target.is_none_or(|to| !self.never_return.contains(&to))
    }

    /// Adds the functions that reach no return, until no more are found. An unknown way out
    /// counts as a return.
    fn find_never_return(&mut self) {
        let starts: Vec<u64> = self.roots.iter().copied().collect();
        loop {
            let found: Vec<u64> = starts
                .iter()
                .copied()
                .filter(|start| !self.never_return.contains(start) && !self.can_return(*start))
                .collect();
            if found.is_empty() {
                return;
            }
            self.never_return.extend(found);
        }
    }

    fn can_return(&self, start: u64) -> bool {
        let mut seen = HashSet::new();
        let mut pending = vec![start];
        while let Some(mut ip) = pending.pop() {
            loop {
                if ip != start && self.roots.contains(&ip) {
                    if !self.never_return.contains(&ip) {
                        return true;
                    }
                    break;
                }
                if !seen.insert(ip) {
                    break;
                }
                let Some(at) = self.index(ip) else {
                    return true;
                };
                let i = &self.instructions[at];
                match self.next(i) {
                    Next::Return => return true,
                    Next::Indirect(slot) => {
                        let nid = slot.and_then(|slot| self.imports.get(&slot));
                        if nid.is_none_or(|nid| !NEVER_RETURN.contains(&nid.as_str())) {
                            return true;
                        }
                        break;
                    }
                    Next::Stop => break,
                    Next::Call(target) if !self.returns_from(i, target) => break,
                    Next::Jump(to) => {
                        ip = to;
                        continue;
                    }
                    Next::Either(to) => pending.push(to),
                    Next::Table(targets) => {
                        pending.extend(targets);
                        break;
                    }
                    Next::Fall | Next::Call(_) => {}
                }
                ip = i.next_ip();
            }
        }
        false
    }

    /// The direct callers of each function in `wanted`.
    pub fn callers(&self, wanted: &BTreeSet<u64>) -> BTreeMap<u64, Vec<u64>> {
        let mut callers = BTreeMap::<u64, Vec<u64>>::new();
        for i in &self.instructions {
            let target = match i.op0_kind() {
                OpKind::NearBranch64 => i.near_branch_target(),
                _ => continue,
            };
            if wanted.contains(&target) {
                callers.entry(target).or_default().push(i.ip());
            }
        }
        callers
    }

    /// Instructions that set the direction flag, or load every flag.
    pub fn direction_writers(&self) -> Vec<u64> {
        let df = iced_x86::RflagsBits::DF;
        let writers = self.instructions.iter();
        writers
            .filter(|i| (i.rflags_modified() & !i.rflags_cleared()) & df != 0)
            .map(Instruction::ip)
            .collect()
    }
}

/// The number the lift uses for a whole 64-bit register.
pub fn whole(register: Register) -> Option<usize> {
    register.is_gpr64().then(|| register.number())
}
