//! The PS5 save libraries over the PS4 ones. A PS5 title imports the same calls from
//! `libSceSaveData_native` and `libSceSaveDataDialog.native`, so the calls both consoles share
//! run the registered function (one set of mounts, one session; the transaction resources and
//! `sceSaveDataPrepare` are `save_data/transactions.rs`), and two have a new form:
//!
//! - `sceSaveDataMount3(request, result)`: the mount request with a block count for the system
//!   before the mode (user at 0, directory name pointer at 8, blocks at 16, system blocks at 24,
//!   mode at 32, transaction resource at 40). It is run as `sceSaveDataMount2`, whose mode is at
//!   24: a read there is answered from 32, and the mount is the same one.
//!   reference-matched: rps5e `ps5hle/savedata.rs:690-712` (both layouts, the same mount).
//! - `sceSaveDataUmount2(mode, mount point)`: `sceSaveDataUmount` of the second argument. Modes 0
//!   and 1 ask for nothing else (Tetris unmounts with 1, run 36): rps5e backs up only for bit 16
//!   (`savedata.rs:103,756-775`), and AnyPS5 only for 0x10000, calling 1 `BACKUP_FORCE`
//!   (`SaveData.hpp:29-30`, `Export.cpp` `umount2`). The backup mode, which tells its end through
//!   an event this runtime does not have, fails by name, and so does any other bit: AnyPS5 throws
//!   on one and rps5e ignores it.

use std::sync::Arc;

use crate::ps5_args::Rearranged;
use crate::{Args, GuestCall, GuestCallResult, Registry, RegistryError, Value};

const SAVES: &str = "libSceSaveData";
const SAVES5: &str = "libSceSaveData_native";
const DIALOG: &str = "libSceSaveDataDialog";
const DIALOG5: &str = "libSceSaveDataDialog.native";
const MOUNT2: &str = "0z45PIH+SNI";
const UNMOUNT: &str = "BMR4F-Uek3E";
const MODE: u64 = 24;
const MODE3: u64 = 32;
const PARAMETER: u64 = 0x809f_0000;
/// The unmount modes: a backup, and the bit that alone asks for nothing more.
const BACKUP: u32 = 0x1_0000;
const FORCE: u32 = 0x1;
const CREATE: &str = "sceSaveDataCreateTransactionResource";
const DELETE: &str = "sceSaveDataDeleteTransactionResource";

/// (the PS5 library, the PS4 library, NID, name, arity) of every call with one form.
const SHARED: [(&str, &str, &str, &str, usize); 21] = [
    (SAVES5, SAVES, "dyIhnXq-0SM", "sceSaveDataDirNameSearch", 2),
    (SAVES5, SAVES, "85zul--eGXs", "sceSaveDataSetParam", 4),
    (SAVES5, SAVES, "ie7qhZ4X0Cc", "sceSaveDataCommit", 1),
    (SAVES5, SAVES, "j8xKtiFj0SY", "sceSaveDataGetEventResult", 2),
    (SAVES5, SAVES, "2mfSRGdshtk", "sceSaveDataConvert", 1),
    (
        SAVES5,
        SAVES,
        "8EA5OMIL1lQ",
        "sceSaveDataGetConvertProgress",
        1,
    ),
    (
        SAVES5,
        SAVES,
        "oQySEUfgXRA",
        "sceSaveDataSetupSaveDataMemory2",
        2,
    ),
    (
        SAVES5,
        SAVES,
        "QwOO7vegnV8",
        "sceSaveDataGetSaveDataMemory2",
        1,
    ),
    (
        SAVES5,
        SAVES,
        "cduy9v4YmT4",
        "sceSaveDataSetSaveDataMemory2",
        1,
    ),
    (SAVES5, SAVES, "TywrFKCoLGY", "sceSaveDataInitialize3", 1),
    (SAVES5, SAVES, "S1GkePI17zQ", "sceSaveDataDelete", 1),
    (SAVES5, SAVES, "yKDy8S5yLA0", "sceSaveDataTerminate", 0),
    (SAVES5, SAVES, "gjRZNnw0JPE", CREATE, 1),
    (SAVES5, SAVES, "lJUQuaKqoKY", DELETE, 1),
    (SAVES5, SAVES, "sDCBrmc61XU", "sceSaveDataPrepare", 2),
    (SAVES5, SAVES, "Z7z6HXWORJY", "sceSaveDataSaveIconByPath", 2),
    (
        DIALOG5,
        DIALOG,
        "s9e3+YpRnzw",
        "sceSaveDataDialogInitialize",
        0,
    ),
    (
        DIALOG5,
        DIALOG,
        "YuH2FA7azqQ",
        "sceSaveDataDialogTerminate",
        0,
    ),
    (DIALOG5, DIALOG, "4tPhsP6FpDI", "sceSaveDataDialogOpen", 1),
    (
        DIALOG5,
        DIALOG,
        "KK3Bdg1RWK0",
        "sceSaveDataDialogUpdateStatus",
        0,
    ),
    (
        DIALOG5,
        DIALOG,
        "yEiJ-qqr6Cg",
        "sceSaveDataDialogGetResult",
        1,
    ),
];

/// Call after the save family; its calls are registered only for a run that has one.
pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    for (library, shared, nid, name, arity) in SHARED {
        if let Some(inner) = registry.function(shared, nid) {
            registry.register_with_arity(library, nid, name, arity, inner)?;
        }
    }
    if let Some(mount) = registry.function(SAVES, MOUNT2) {
        registry.register_with_arity(
            SAVES5,
            "ZP4e7rlzOUk",
            "sceSaveDataMount3",
            2,
            Arc::new(move |args| mount(&MountRequest(args))),
        )?;
    }
    if let Some(unmount) = registry.function(SAVES, UNMOUNT) {
        const NAME: &str = "sceSaveDataUmount2";
        registry.register_with_arity(
            SAVES5,
            "uW4vfTwMQVo",
            NAME,
            2,
            Arc::new(move |args| {
                let (mode, point) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
                if point == 0 {
                    return Ok(Value::Integer(PARAMETER));
                }
                if mode as u32 & !FORCE != 0 {
                    let reason = match mode as u32 & BACKUP != 0 {
                        true => "backing up on unmount is not served",
                        false => "a mode bit that the references disagree on",
                    };
                    return Err(RegistryError::new(NAME, format!("mode {mode:#x}"), reason));
                }
                unmount(&Rearranged {
                    caller: args,
                    integers: [point, 0, 0, 0, 0, 0],
                })
            }),
        )?;
    }
    Ok(())
}

/// A `sceSaveDataMount3` call read as a `sceSaveDataMount2` one.
struct MountRequest<'a>(&'a dyn Args);

impl Args for MountRequest<'_> {
    fn integer(&self, index: usize) -> Option<u64> {
        self.0.integer(index)
    }

    fn xmm(&self, index: usize) -> Option<u128> {
        self.0.xmm(index)
    }

    fn stack(&self, index: usize) -> Option<u64> {
        self.0.stack(index)
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let request = self.integer(0).unwrap_or(0);
        let moved = address == request.wrapping_add(MODE);
        let address = if moved {
            request.wrapping_add(MODE3)
        } else {
            address
        };
        self.0.read_memory(address, bytes)
    }

    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.0.write_memory(address, bytes)
    }

    fn thread_pointer(&self) -> Option<u64> {
        self.0.thread_pointer()
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        self.0.guest_call(call)
    }
}
