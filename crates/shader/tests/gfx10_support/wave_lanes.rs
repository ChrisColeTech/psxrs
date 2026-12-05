//! Reads of other lanes in the 64-lane interpreter, as the ISA text has them (DPP16 and the
//! permlanes). It shares nothing with the translator.

use shader::gfx10::{Control, DppControl, Instruction, Register};

use super::{EXEC, LANES, Wave};

/// The lane `lane` reads under a DPP16 pattern; `None` when that is outside its row.
fn dpp_source(pattern: u16, lane: usize) -> Option<usize> {
    let (row, within) = (lane & !15, lane & 15);
    let amount = usize::from(pattern & 15);
    Some(match pattern {
        0..=0xff => (lane & !3) | ((usize::from(pattern) >> (2 * (lane & 3))) & 3),
        0x101..=0x10f if within + amount < 16 => lane + amount,
        0x111..=0x11f if within >= amount => lane - amount,
        0x121..=0x12f => row | ((within + 16 - amount) % 16),
        0x140 => row | (15 - within),
        0x141 => (lane & !7) | (7 - (lane & 7)),
        0x150..=0x15f => row | amount,
        0x160..=0x16f => row | (within ^ amount),
        0x101..=0x11f => return None,
        other => panic!("pattern {other:#x}"),
    })
}

impl Wave {
    fn exec_on(&self, lane: usize) -> bool {
        let exec = u64::from(self.scalar[EXEC + 1]) << 32 | u64::from(self.scalar[EXEC]);
        exec >> lane & 1 == 1
    }

    /// A DPP16 form: the first source of each lane as read from its source lane (0 when that
    /// is out of bounds or off without `fi`), and whether each lane writes.
    pub(super) fn dpp(
        &self,
        instruction: &Instruction,
        mut values: [[u32; 3]; LANES],
    ) -> ([[u32; 3]; LANES], [bool; LANES]) {
        let Control::Dpp(control) = instruction.control else {
            return (values, [true; LANES]);
        };
        let DppControl {
            pattern,
            row_mask,
            bank_mask,
            bound_zero,
            fetch_inactive,
        } = control;
        let Register::Vgpr(register) = instruction.sources[0].register else {
            panic!("{instruction:?}");
        };
        let register = &self.vector[usize::from(register)];
        let mut writes = [false; LANES];
        for lane in 0..LANES {
            let source = dpp_source(pattern, lane);
            let valid = source.filter(|source| fetch_inactive || self.exec_on(*source));
            values[lane][0] = valid.map_or(0, |source| register[source]);
            let row = row_mask >> (lane / 16) & 1 == 1;
            let bank = bank_mask >> (lane / 4 % 4) & 1 == 1;
            writes[lane] = row && bank && (bound_zero || valid.is_some());
        }
        (values, writes)
    }

    /// `ds_bpermute_b32`: each lane that is on reads the data register of lane
    /// `(address + offset) / 4` of its 32 lanes, or 0 when that lane is off.
    pub(super) fn backward_permute(&mut self, instruction: &Instruction) {
        let Control::Immediate(offset) = instruction.control else {
            panic!("{instruction:?}");
        };
        let registers = [&instruction.sources[0], &instruction.sources[1]];
        let [address, data] = registers.map(|operand| match operand.register {
            Register::Vgpr(number) => self.vector[usize::from(number)],
            other => panic!("{other:?}"),
        });
        let Some(Register::Vgpr(destination)) = instruction.destination.map(|d| d.register) else {
            panic!("{instruction:?}");
        };
        let mut result = self.vector[usize::from(destination)];
        for lane in (0..LANES).filter(|lane| self.exec_on(*lane)) {
            let index = (address[lane].wrapping_add(u32::from(offset)) >> 2 & 31) as usize;
            let target = lane & !31 | index;
            result[lane] = if self.exec_on(target) {
                data[target]
            } else {
                0
            };
        }
        self.vector[usize::from(destination)] = result;
    }

    /// `v_permlane16_b32` and `v_permlanex16_b32`: `op_sel` bit 0 is `fi`, bit 1 `bound_ctrl`.
    pub(super) fn permlane(&mut self, instruction: &Instruction) {
        let Control::Output { halves, .. } = instruction.control else {
            panic!("{instruction:?}");
        };
        let (fetch_inactive, bound_zero) = (halves & 1 == 1, halves & 2 == 2);
        let cross = instruction.mnemonic() == "v_permlanex16_b32";
        let [source, low, high] = [0, 1, 2].map(|index| &instruction.sources[index]);
        let (low, high) = (self.word(low, 0), self.word(high, 0));
        let Register::Vgpr(source) = source.register else {
            panic!("{instruction:?}");
        };
        let Some(destination) = instruction.destination else {
            panic!("{instruction:?}");
        };
        let Register::Vgpr(destination) = destination.register else {
            panic!("{instruction:?}");
        };
        let read = self.vector[usize::from(source)];
        let mut result = self.vector[usize::from(destination)];
        for lane in (0..LANES).filter(|lane| self.exec_on(*lane)) {
            let within = lane & 15;
            let row = (lane & !15) ^ if cross { 16 } else { 0 };
            let selects = if within < 8 { low } else { high };
            let target = row | (selects >> (4 * (within & 7)) & 15) as usize;
            result[lane] = match (fetch_inactive || self.exec_on(target), bound_zero) {
                (true, _) => read[target],
                (false, true) => 0,
                (false, false) => result[lane],
            };
        }
        self.vector[usize::from(destination)] = result;
    }
}
