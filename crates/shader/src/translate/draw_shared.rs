//! A gfx7 draw's data share as one `Private` array per invocation (`translate/shared.rs`,
//! `backend/spirv/shared.rs`). A fragment shader has no `Workgroup` storage, and the console
//! keeps a draw's LDS per wave; the known use (`v1 = lane << 2`, `m0 = 0x10000`, no barrier)
//! is each lane's own hex scratch, written and read at that lane's address.
//!
//! **The proof** is the one `thread_private.rs` proves for a compute group's own memory: every
//! access is at `factor * lane + offset` over the device subgroup's lanes. When two accesses'
//! offsets are closer than `factor`, no two invocations' dwords meet and the array is
//! `factor * 32` dwords. The thread number is the pixel's subgroup lane
//! (`Input::SubgroupLane`).
//!
//! **Another invocation's dword.** An offset of `shift * factor + slice` names the dword of
//! the lane `shift` above this one, at the same array place. Its value is read with a subgroup
//! shuffle from that lane (`translate/shared.rs::shared_load`), which is exact when the lane
//! stays inside the device's 32-lane subgroup; a shift of 32 lanes or more is another
//! subgroup's dword and is refused by name, except a shift of whole 64-lane waves, which names
//! no lane of the wave: the invocation's own dword in another slot (a hex scratch of several
//! slots, `offset = 64 * factor * slot`). A *write* to another invocation's dword would need
//! the owner lane to store what this one computed, which the model does not do: it is refused.
//!
//! **The array's size.** It is the reach the accesses prove, `factor * 31 + high + 1`, as large
//! as the console's own 64 KiB of LDS at most; a larger reach is refused by name.

use std::collections::HashMap;

use super::thread_private::{Line, Lines};
use crate::constants::gfx10::FIELD_SHARED;
use crate::constants::{WAVE_SHARED_DWORDS, WAVE32_LANES, WAVE64_LANES};
use crate::model::{Error, Operation, Program, ValueId, ValueKind};
use crate::translate::Translator;

/// Why a draw's data share is no `Private` array (the refusal's reason).
pub(in crate::translate) enum Fault {
    /// An access is not at `factor * lane + offset`, or two accesses have different factors.
    Unknown,
    /// A dword below the wave's first.
    Before,
    /// A write names another invocation's dword.
    WriteOther,
    /// An access names another subgroup's dword.
    OtherSubgroup,
    /// The proven reach is past the console's own LDS.
    Reach,
}

/// One access: a read (`write` false) or a store/update, at `dword`.
#[derive(Clone, Copy)]
pub(in crate::translate) struct Access {
    pub dword: ValueId,
    pub write: bool,
}

/// `(factor, offset)` of an access, when the thread-private proof can name it.
pub(in crate::translate) fn line(program: &Program, dword: ValueId) -> Option<Line> {
    let mut lines = Lines {
        program,
        group: i64::from(WAVE32_LANES),
        assumed: HashMap::new(),
        seen: HashMap::new(),
    };
    lines.line(dword)
}

/// How many dwords the private array needs, when every access's dword is on the wave's
/// mapped lanes (`factor * lane + offset`), with stores and updates on the invocation's own.
pub(in crate::translate) fn draw_array(
    program: &Program,
    accesses: &[Access],
) -> Result<u32, Fault> {
    let mut lines = Lines {
        program,
        group: i64::from(WAVE32_LANES),
        assumed: HashMap::new(),
        seen: HashMap::new(),
    };
    let (mut factor, mut high) = (0i64, 0i64);
    for access in accesses {
        let (found, offset) = lines.line(access.dword).ok_or(Fault::Unknown)?;
        if found <= 0 || (factor != 0 && found != factor) {
            return Err(Fault::Unknown);
        }
        factor = found;
        if offset < 0 {
            return Err(Fault::Before);
        }
        // A shift of whole waves names no other lane of the console's 64: it is this
        // invocation's own dword in another slot (shadPS4 keeps a fragment's LDS per lane by
        // the offset, `frontend/translate/data_share.cpp:235-239, 285-289`).
        let shift = offset / found;
        let own = shift % i64::from(WAVE64_LANES) == 0;
        if access.write && !own {
            return Err(Fault::WriteOther);
        }
        if !own && shift.abs() >= i64::from(WAVE32_LANES) {
            return Err(Fault::OtherSubgroup);
        }
        high = high.max(offset);
    }
    let last = factor * i64::from(WAVE32_LANES - 1) + high;
    let length = u32::try_from(last + 1).map_err(|_| Fault::Reach)?;
    match length > WAVE_SHARED_DWORDS {
        true => Err(Fault::Reach),
        false => Ok(length),
    }
}

impl Translator<'_> {
    /// A draw's data share: every access must be on the wave's mapped lanes, and the array is
    /// as large as those addresses can reach. A write to another invocation's dword, an
    /// access another subgroup holds, or a reach past the console's LDS is refused by name.
    ///
    /// The Global Data Share is not the data share: `ds_append` and the `ds_*` GDS forms are
    /// one storage buffer kept on the device (`gds.rs`), and a draw's private array has no
    /// part in them.
    pub(in crate::translate) fn check_draw_shared(&mut self) -> Result<(), Error> {
        if !self.draw_shared() {
            return Ok(());
        }
        let mut accesses = Vec::new();
        for operation in &self.program.block {
            if let Operation::Shared {
                dword, gds: false, ..
            } = operation
            {
                accesses.push(Access {
                    dword: *dword,
                    write: true,
                });
            }
        }
        for value in &self.program.values {
            if let ValueKind::SharedWord { dword } = value.kind {
                accesses.push(Access {
                    dword,
                    write: false,
                });
            }
        }
        if accesses.is_empty() {
            return Ok(());
        }
        let length = draw_array(&self.program, &accesses);
        let length = match length {
            Ok(length) => length,
            Err(fault) => {
                let offset = self.shared.draw_first.unwrap_or(0);
                return Err(self.refuse_draw_shared(offset, fault));
            }
        };
        self.program.draw_shared = Some(length);
        Ok(())
    }

    /// The refusal for a draw's data share that is no private array, named by its cause.
    fn refuse_draw_shared(&self, offset: usize, fault: Fault) -> Error {
        let reason = match fault {
            Fault::Unknown => {
                "the LDS access is not factor * lane + offset, so it may be another \
                 invocation's"
            }
            Fault::Before => "the LDS access is before the wave's first dword",
            Fault::WriteOther => {
                "a draw's LDS write names another invocation's dword, which the private array \
                 can't store"
            }
            Fault::OtherSubgroup => {
                "the LDS access reaches another subgroup's dwords, so no subgroup shuffle can \
                 read it"
            }
            Fault::Reach => "the LDS access reaches past the console's 64 KiB of data share",
        };
        Error::decode(
            self.binary.generation,
            offset,
            FIELD_SHARED,
            format!("{reason}; a draw's data share is a private array"),
        )
    }
}
