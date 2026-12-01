//! Where the guest can continue inside a function (W-LIFT7): the landing pads, which the loader
//! checks, and the return address of every call to a `setjmp`. A call reaches one directly (inside
//! its own library), through an import stub (`jmp [slot]`), or as `call [slot]`. A `longjmp` to
//! any other place stops by name, so the uses that cannot be listed are counted.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use translator::DecodedFunction;

/// `setjmp`, `_setjmp` and `sigsetjmp`.
const SETJMP: [&str; 3] = ["gNQ1V2vfXDE", "sjpkrhugvVI", "aRo9AhFUXcM"];

/// What was found, for the build's manifest.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct ResumeCounts {
    pub landing_pads: u64,
    /// Functions whose LSDA the loader did not believe; none of their pads is listed.
    pub rejected_lsdas: u64,
    /// LSDAs of functions the linker removed: not used, and not a fault.
    pub removed_lsdas: u64,
    pub setjmp_calls: u64,
    /// `setjmp` reached by a jump, or its address read from its slot. A `longjmp` back to where
    /// such a use returns stops.
    pub setjmp_unlisted: u64,
}

/// The `setjmp` functions the modules export, at their load addresses.
pub fn exported_setjmps(exports: &[relinker::ExportManifest]) -> BTreeSet<u64> {
    exports
        .iter()
        .filter(|export| SETJMP.contains(&export.nid.as_str()))
        .map(|export| export.address)
        .collect()
}

/// One module's addresses and where its code is: everything is at its load address.
pub struct Module<'a> {
    pub image_base: u64,
    pub image: &'a [u8],
    pub setjmp_slots: BTreeSet<u64>,
    pub setjmps: &'a BTreeSet<u64>,
}

impl<'a> Module<'a> {
    pub fn new(
        module: &'a loader::model::LiftModule,
        bias: u64,
        setjmps: &'a BTreeSet<u64>,
    ) -> Self {
        let slots = module.imports.iter();
        let slots = slots.filter(|import| SETJMP.contains(&import.nid.as_str()));
        Self {
            image_base: module.image_base.wrapping_add(bias),
            image: &module.image,
            setjmp_slots: slots.map(|import| import.slot.wrapping_add(bias)).collect(),
            setjmps,
        }
    }

    /// The slot that an import stub (`jmp [rip + distance]`) at `address` reads.
    fn stub_slot(&self, address: u64) -> Option<u64> {
        let at = usize::try_from(address.checked_sub(self.image_base)?).ok()?;
        let bytes = self.image.get(at..at.checked_add(6)?)?;
        let distance = i32::from_le_bytes(bytes[2..].try_into().ok()?);
        (bytes[..2] == [0xff, 0x25]).then(|| address.wrapping_add(6).wrapping_add(distance as u64))
    }

    fn is_setjmp(&self, address: u64) -> bool {
        let stub = self.stub_slot(address);
        self.setjmps.contains(&address)
            || stub.is_some_and(|slot| self.setjmp_slots.contains(&slot))
    }

    /// Adds the return address of the function's every `setjmp` call to `points`.
    pub fn add(
        &self,
        function: &DecodedFunction,
        points: &mut BTreeSet<u64>,
        counts: &mut ResumeCounts,
    ) {
        for i in &function.instructions {
            let reads_slot = i.is_ip_rel_memory_operand()
                && self.setjmp_slots.contains(&i.ip_rel_memory_address());
            let near = i.near_branch_target();
            if (i.is_call_near() && self.is_setjmp(near))
                || (i.is_call_near_indirect() && reads_slot)
            {
                points.insert(i.next_ip());
                counts.setjmp_calls += 1;
            } else if (reads_slot && self.stub_slot(i.ip()).is_none())
                || (i.is_jmp_short_or_near() && self.is_setjmp(near))
            {
                counts.setjmp_unlisted += 1;
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/resume_points.rs"]
mod tests;
