//! Builds the AppKit window adapter on macOS (docs/13 §4.5): a plain-Obj-C archive behind the
//! C header, linked into the `front` crate so its `#[cfg(target_os = "macos")]` window backend
//! can call the C ABI. Non-macOS targets build nothing here: the AppKit backend and its FFI are
//! compiled out, so the Windows CI stays green without the adapter.

use std::error::Error;
use std::process::Command;

/// Compiles one adapter source into `object`. No `unwrap`/`expect`: a failure is an error.
fn compile(source: &str, object: &str) -> Result<(), Box<dyn Error>> {
    let mut command = match std::env::var("PSXRS_CC") {
        Ok(cc) => Command::new(cc),
        Err(_) => {
            let mut cc = Command::new("xcrun");
            cc.arg("--sdk").arg("macosx").arg("clang");
            cc
        }
    };
    let status = command
        .args(["-fobjc-arc", "-O2", "-I", "include", "-I", "adapter", "-c"])
        .arg(format!("adapter/{source}"))
        .arg("-o")
        .arg(object)
        .status()?;
    match status.success() {
        true => Ok(()),
        false => Err(format!("compiling adapter/{source} failed: {status}").into()),
    }
}

/// Archives every `objects` file into `archive_path`.
fn archive_objects(archive_path: &str, objects: &[String]) -> Result<(), Box<dyn Error>> {
    let status = Command::new("ar")
        .arg("rcs")
        .arg(archive_path)
        .args(objects)
        .status()?;
    match status.success() {
        true => Ok(()),
        false => Err(format!("archiving {archive_path} failed: {status}").into()),
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return Ok(());
    }
    for source in [
        "adapter/appkit.m",
        "adapter/appkit_panel.m",
        "adapter/appkit_window.m",
        "adapter/appkit_internal.h",
        "include/psxrs_front.h",
    ] {
        println!("cargo:rerun-if-changed={source}");
    }
    println!("cargo:rerun-if-env-changed=PSXRS_CC");

    let out = std::env::var("OUT_DIR")?;
    let archive = format!("{out}/libpsxrs_front_adapter.a");
    // A previous build's members and object files may linger in OUT_DIR; start the archive
    // fresh so no stale symbol (an older adapter) is ever linked.
    std::fs::remove_file(&archive).ok();
    let mut objects = Vec::new();
    for source in ["appkit.m", "appkit_panel.m", "appkit_window.m"] {
        let object = format!("{out}/{}.o", source.trim_end_matches(".m"));
        compile(source, &object)?;
        objects.push(object);
    }
    archive_objects(&archive, &objects)?;

    println!("cargo:rustc-link-search=native={out}");
    println!("cargo:rustc-link-lib=static=psxrs_front_adapter");
    for framework in ["AppKit", "QuartzCore", "Metal", "Foundation"] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
    Ok(())
}
