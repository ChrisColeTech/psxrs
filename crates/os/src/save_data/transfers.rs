//! `sceSaveDataTransferringMount(request, result)`: a mount for a transfer, read-only with no
//! block request. The struct is `user` at 0, `titleId` (ignored, as the reference ignores it),
//! `dirName` at 16, `fingerprint` at 24. reference-matched: PS4Recomp
//! `libSceSaveData/ps4_savedata.c:633-638` (`sd_mount_internal(..., 0, MODE_RDONLY, ...)`).

use super::layout::word;
use super::mounting::{MODE_READ_ONLY, mount};
use super::{PARAMETER, Saves};
use crate::{Args, RegistryError};

pub(super) fn transferring(args: &dyn Args, saves: &Saves) -> Result<u64, RegistryError> {
    let request = args.integer(0).unwrap_or(0);
    if request == 0 {
        return Ok(PARAMETER);
    }
    let name = word(args, request + 16)?;
    mount(args, saves, request, None, (name, 0), MODE_READ_ONLY)
}
