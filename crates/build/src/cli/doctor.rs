//! `doctor` and `contract` (docs/03): what this machine has for a lift build, in nxrs-build's
//! `ok   <check>` / `FAIL <check>` lines (exit 1 when a check fails); and the verbs the launcher
//! drives. Neither carries a version number: the launcher gates nothing on them.

use crate::constants::{compile, out, words};

pub fn run() -> i32 {
    let compiler = crate::lift::clang().and_then(|clang| {
        let identity = crate::lift::identity(&clang)?;
        let first = identity
            .lines()
            .next()
            .unwrap_or_default()
            .trim()
            .to_owned();
        Ok(format!("{} ({first})", clang.display()))
    });
    let needed = compile::MEMORY_RESERVE_BYTES + compile::UNIT_BASE_BYTES;
    let memory = crate::services::platform::available_bytes().and_then(|free| {
        let text = format!("{:.1} GB", free as f64 / f64::from(1u32 << 30));
        if free >= needed {
            Ok(text)
        } else {
            Err(format!("{text}: a lift build waits until more is free"))
        }
    });
    let checks = vec![
        (
            words::CHECK_COMPILER,
            compiler.map_err(|error| error.to_string()),
        ),
        (words::CHECK_MEMORY, memory),
    ];
    // MoltenVK is the Mac's Vulkan driver (docs/13 §4.6); the Windows `doctor` does not check it.
    #[cfg(not(windows))]
    let checks = {
        let mut checks = checks;
        checks.push((
            words::CHECK_VULKAN,
            crate::services::platform::vulkan_driver(),
        ));
        checks
    };
    let mut failed = false;
    for (label, check) in checks {
        match check {
            Ok(text) => println!("{} {label} {text}", words::CHECK_OK),
            Err(text) => {
                failed = true;
                println!("{} {label} {text}", words::CHECK_FAIL);
            }
        }
    }
    if failed {
        out::EXIT_FAILED
    } else {
        out::EXIT_OK
    }
}

pub fn contract() -> i32 {
    print!("{}", words::CONTRACT);
    out::EXIT_OK
}
