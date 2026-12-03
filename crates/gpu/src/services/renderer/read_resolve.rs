//! Fresh parent traversal, followed by exact hole-free terminal unions within this use only.
use super::{Plan, Scratch, Words};
use crate::constants::{DESCRIPTOR_SPAN_BYTES, READ_PLAN_RANGE};
use crate::model::Error;
use crate::services::{
    measured::{self, Kind},
    renderer::stages,
};
use os::GuestAccess;

impl Scratch {
    pub(super) fn prepare(&mut self, plan: &Plan, user: &[u32], memory: &dyn GuestAccess) {
        self.locations.clear();
        self.words.clear();
        self.words.resize_with(plan.fields.len(), Words::default);
        for (index, field) in plan.fields.iter().enumerate() {
            let slot = &mut self.words[index];
            if field.count > slot.value.len() {
                slot.error = Some(Error::Request(READ_PLAN_RANGE.into()));
                continue;
            }
            slot.count = field.count;
            match stages::terminal(&field.path, user, memory, field.count) {
                Ok(Some(address)) => self.locations.push((address, index)),
                Ok(None) => {
                    let start = field.path.register as usize;
                    slot.value[..field.count].copy_from_slice(&user[start..start + field.count]);
                }
                Err(error) => slot.error = Some(error),
            }
        }
        self.locations.sort_unstable();
        let mut first = 0;
        while first < self.locations.len() {
            let (start, index) = self.locations[first];
            let mut end = start + plan.fields[index].count as u64 * 4;
            let mut next = first + 1;
            while let Some(&(address, index)) = self.locations.get(next) {
                let last = address + plan.fields[index].count as u64 * 4;
                if address > end || last.max(end) - start > DESCRIPTOR_SPAN_BYTES as u64 {
                    break;
                }
                end = end.max(last);
                next += 1;
            }
            self.bytes.resize((end - start) as usize, 0);
            let read = measured::read(Kind::Descriptors, start, end - start, || {
                memory.read(start, &mut self.bytes)
            });
            if read.is_err() {
                // The union may cross a boundary the underlying reader handles separately.
                // Re-run the original field reads in their original order, including pointer
                // hops, and defer their exact errors to the original binding consumption order.
                self.exact(plan, user, memory);
                return;
            }
            for &(address, index) in &self.locations[first..next] {
                let slot = &mut self.words[index];
                let offset = (address - start) as usize;
                for (word, bytes) in slot.value[..slot.count].iter_mut().zip(
                    self.bytes[offset..offset + slot.count * 4]
                        .as_chunks::<4>()
                        .0,
                ) {
                    *word = u32::from_le_bytes(*bytes);
                }
            }
            first = next;
        }
    }

    fn exact(&mut self, plan: &Plan, user: &[u32], memory: &dyn GuestAccess) {
        for (field, slot) in plan.fields.iter().zip(&mut self.words) {
            if field.count > slot.value.len() {
                continue;
            }
            match stages::words_at(&field.path, user, memory, field.count) {
                Ok(words) => {
                    slot.value[..field.count].copy_from_slice(&words);
                    slot.error = None;
                }
                Err(error) => slot.error = Some(error),
            }
        }
    }
}
