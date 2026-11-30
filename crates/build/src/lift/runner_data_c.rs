//! The generated C for the guest-visible data page: one writable object per exported data
//! symbol (`os::SYMBOLS`), the "eboot.bin" program-name string, and `__progname`'s pointer.

use std::fmt::Write;

use super::model::LiftError;
use super::runner_c;

/// Emits the `lx_data` table plus the page initialization and lookup functions, after the
/// runner image that declares `commit_guest` and before `main` binds imports.
pub fn write_host_data(out: &mut String) -> Result<(), LiftError> {
    out.push_str("static const LxDatum lx_data[]={");
    let page = u32::try_from(runner_c::LX_DATA_SIZE)
        .map_err(|_| LiftError("LX_DATA_SIZE does not fit the layout".to_owned()))?;
    let name = u32::try_from(runner_c::LX_DATA_NAME)
        .map_err(|_| LiftError("LX_DATA_NAME does not fit the layout".to_owned()))?;
    if name + 16 > page {
        return Err(LiftError("LX_DATA_NAME does not fit the page".to_owned()));
    }
    let mut cursor: u32 = 0;
    for symbol in os::SYMBOLS {
        let size = symbol.size;
        let end = cursor
            .checked_add(size)
            .filter(|end| *end <= name)
            .ok_or_else(|| {
                LiftError(format!(
                    "host data page overflows at {} ({} bytes)",
                    symbol.name, size
                ))
            })?;
        let _ = write!(out, "{{\"{}\",0x{cursor:x},{size},", symbol.nid);
        match symbol.init {
            os::HostDataInit::Bytes(bytes) => {
                let escaped: String = bytes.iter().map(|byte| format!("\\x{byte:02x}")).collect();
                let _ = write!(out, "\"{escaped}\",0}},");
            }
            os::HostDataInit::PrognamePointer => {
                let _ = write!(out, "0,1}},");
            }
            os::HostDataInit::Identity => {
                let _ = write!(out, "0,0}},");
            }
        }
        cursor = (end + 7) & !7;
    }
    out.push_str("{0,0,0,0,0}};\n");
    out.push_str(super::runner_image_c::HOST_DATA);
    Ok(())
}
