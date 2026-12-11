//! The macOS single-process runner, assembled from `runner_macos_c`'s C parts and the shared tables
//! (`runner.rs`'s `write_modules`/`write_tls`/`write_imports`, `runner_data_c::write_host_data`).
//! `runner::source` delegates here on non-Windows; the Windows assembler is untouched.

use std::fmt::Write;

use super::model::LiftError;
use super::runner_c::LX_DATA_NAME;
use relinker::NativeManifest;

pub fn source(manifest: &NativeManifest, entry: u64) -> Result<String, LiftError> {
    let hosts = super::runner::host_imports(manifest);
    let mut out = String::from(super::runner_macos_c::HEADER);
    out.push_str(super::runner_macos_c::HOST_ACCESS);
    let _ = writeln!(
        out,
        "#define LX_DATA_SIZE {:#x}ull\n#define LX_DATA_NAME {:#x}ull",
        super::runner_c::LX_DATA_SIZE,
        LX_DATA_NAME
    );
    out.push_str(&super::runtime::runner_guest(manifest.runtime.guest));
    out.push_str(super::runner_macos_c::IMAGE);
    out.push_str(super::runner_macos_c::TRANSPORT);
    out.push_str(super::runner_macos_c::CPU);
    out.push_str(super::runner_macos_c::FAULT);
    super::runner::write_modules(&mut out, manifest);
    super::runner::write_tls(&mut out, manifest);
    super::runner::write_imports(&mut out, manifest, &hosts);
    super::runner_data_c::write_host_data(&mut out)?;
    let _ = writeln!(out, "static const uint64_t inits[]={{");
    for initializer in &manifest.runtime.initializers {
        let _ = writeln!(out, "0x{initializer:x}ull,");
    }
    let _ = writeln!(out, "0}};");
    let boundary = manifest.runtime.boundary.as_ref();
    let address = boundary.map_or(0, |value| value.address);
    let callsite = boundary.map_or(0, |value| value.callsite);
    let main = super::runner_macos_c::MAIN
        .replace(
            "@STACK@",
            &format!("{:#x}", manifest.runtime.main_stack_size),
        )
        .replace("@BOUNDARY@", &format!("{address:x}"))
        .replace("@CALLSITE@", &format!("{callsite:x}"))
        .replace("@ENTRY@", &format!("{entry:x}"))
        .replace(
            "@ARGC@",
            &crate::constants::guest::ARGUMENT_COUNT.to_string(),
        );
    out.push_str(&main);
    Ok(out)
}
