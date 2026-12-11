//! The data share and buffer stores of the 64-lane interpreter, as the ISA text has them: an
//! instruction's lanes go in lane order, each lane that is on reads (or updates) its bytes,
//! and a byte past the group's memory reads 0 and is never written. It shares nothing with
//! the translator.

use shader::gfx10::{Control, Instruction, Operand, Register};

use super::{EXEC, LANES, M0, Wave};

/// The bytes a form moves at each address, and how many addresses it has.
fn shape(name: &str) -> (usize, usize) {
    match name {
        "ds_read_u8" | "ds_read_i8" | "ds_write_b8" => (1, 1),
        "ds_read_u16" | "ds_read_i16" | "ds_write_b16" => (2, 1),
        "ds_read_u16_d16_hi" | "ds_write_b16_d16_hi" => (2, 1),
        "ds_read_b64" | "ds_write_b64" => (8, 1),
        "ds_read2_b32" | "ds_write2_b32" => (4, 2),
        _ => (4, 1),
    }
}

impl Wave {
    fn byte(&self, at: usize) -> u8 {
        self.shared.get(at).copied().unwrap_or(0)
    }

    fn bytes(&self, at: usize, count: usize) -> u64 {
        let bytes = (0..count).map(|index| u64::from(self.byte(at + index)) << (8 * index));
        bytes.fold(0, |value, byte| value | byte)
    }

    fn put(&mut self, at: usize, count: usize, value: u64) {
        for index in 0..count {
            if let Some(byte) = self.shared.get_mut(at + index) {
                *byte = (value >> (8 * index)) as u8;
            }
        }
    }

    fn vgpr(operand: &Operand) -> usize {
        match operand.register {
            Register::Vgpr(number) => usize::from(number),
            other => panic!("{other:?}"),
        }
    }

    /// One lane's byte addresses: the address register (or M0's low half and the lane's
    /// place) plus the offset, or each offset in its unit for a two-address form.
    fn addresses(
        &self,
        instruction: &Instruction,
        lane: usize,
        size: usize,
        two: bool,
    ) -> Vec<usize> {
        let Control::Immediate(offsets) = instruction.control else {
            panic!("{instruction:?}");
        };
        let name = instruction.mnemonic();
        if name.ends_with("addtid_b32") {
            let base = self.scalar[M0] & 0xffff;
            return vec![base as usize + usize::from(offsets) + 4 * lane];
        }
        let base = self.vector[Self::vgpr(&instruction.sources[0])][lane] as usize;
        match two {
            false => vec![base + usize::from(offsets)],
            true => [offsets & 0xff, offsets >> 8]
                .map(|offset| base + usize::from(offset) * size)
                .to_vec(),
        }
    }

    pub(super) fn data_share(&mut self, instruction: &Instruction) {
        let name = instruction.mnemonic();
        let (size, count) = shape(name);
        let exec = u64::from(self.scalar[EXEC + 1]) << 32 | u64::from(self.scalar[EXEC]);
        let lanes: Vec<usize> = (0..LANES).filter(|lane| exec >> lane & 1 == 1).collect();
        let destination = instruction.destination.as_ref().map(Self::vgpr);
        let data = match name {
            n if n.ends_with("addtid_b32") => instruction.sources.first().map(Self::vgpr),
            _ => instruction.sources.get(1).map(Self::vgpr),
        };
        if name.starts_with("ds_read") {
            // Every lane reads before any register is written.
            let mut loaded = Vec::new();
            for &lane in &lanes {
                for (index, at) in self
                    .addresses(instruction, lane, size, count == 2)
                    .iter()
                    .enumerate()
                {
                    loaded.push((lane, index * size / 4, self.bytes(*at, size)));
                }
            }
            let first = destination.expect("a destination");
            for (lane, step, value) in loaded {
                let old = self.vector[first][lane];
                let word = match name {
                    "ds_read_i8" => value as u8 as i8 as u32,
                    "ds_read_i16" => value as u16 as i16 as u32,
                    "ds_read_u16_d16_hi" => old & 0xffff | (value as u32) << 16,
                    "ds_read_b64" => {
                        self.vector[first + 1][lane] = (value >> 32) as u32;
                        value as u32
                    }
                    _ => value as u32,
                };
                self.vector[first + step][lane] = word;
            }
            return;
        }
        let data = data.expect("data");
        for &lane in &lanes {
            let at = self.addresses(instruction, lane, size, count == 2)[0];
            let value = u64::from(self.vector[data][lane]);
            let old = self.bytes(at, 4) as u32;
            let new = match name {
                "ds_write_b16_d16_hi" => value >> 16,
                "ds_write_b64" => value | u64::from(self.vector[data + 1][lane]) << 32,
                "ds_add_u32" => u64::from(old.wrapping_add(value as u32)),
                "ds_max_rtn_u32" => u64::from(old.max(value as u32)),
                // The first data register is the comparand, the second the new value.
                "ds_cmpst_rtn_b32" => {
                    let swap = self.vector[Self::vgpr(&instruction.sources[2])][lane];
                    u64::from(if u64::from(old) == value { swap } else { old })
                }
                _ => value,
            };
            self.put(at, size, new);
            if let Some(destination) = destination {
                self.vector[destination][lane] = old;
            }
        }
    }

    /// `buffer_store_dword` with an offset register: the byte offset is the register plus the
    /// instruction's offset, in every lane that is on.
    pub(super) fn buffer_store(&mut self, instruction: &Instruction) {
        let Control::Buffer(control) = instruction.control else {
            panic!("{instruction:?}");
        };
        assert!(control.offset_enable && !control.index_enable);
        let exec = u64::from(self.scalar[EXEC + 1]) << 32 | u64::from(self.scalar[EXEC]);
        let (data, offset) = (&instruction.sources[0], &instruction.sources[1]);
        for lane in (0..LANES).filter(|lane| exec >> lane & 1 == 1) {
            let at = self.vector[Self::vgpr(offset)][lane] + u32::from(control.offset);
            self.stored.insert(at, self.vector[Self::vgpr(data)][lane]);
        }
    }
}
