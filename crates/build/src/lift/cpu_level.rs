//! The CPU a lift package's code was compiled for (`toolchain::CPU_LEVEL`). The image uses those
//! instructions anywhere, so a package copied to an older CPU is refused before it starts, with
//! a message, instead of crashing on its first AVX2 instruction.

/// A feature's name, and whether this CPU has it.
#[cfg(target_arch = "x86_64")]
type Feature = (&'static str, fn() -> bool);

/// The features x86-64-v3 adds to the baseline (the x86-64 psABI's micro-architecture levels).
#[cfg(target_arch = "x86_64")]
const V3: [Feature; 8] = [
    ("AVX", || std::arch::is_x86_feature_detected!("avx")),
    ("AVX2", || std::arch::is_x86_feature_detected!("avx2")),
    ("BMI1", || std::arch::is_x86_feature_detected!("bmi1")),
    ("BMI2", || std::arch::is_x86_feature_detected!("bmi2")),
    ("F16C", || std::arch::is_x86_feature_detected!("f16c")),
    ("FMA", || std::arch::is_x86_feature_detected!("fma")),
    ("LZCNT", || std::arch::is_x86_feature_detected!("lzcnt")),
    ("MOVBE", || std::arch::is_x86_feature_detected!("movbe")),
];

/// Whether this CPU runs code built for `level` (none: a package from before levels were
/// recorded, built for baseline x86-64).
pub fn check(level: Option<&str>) -> Result<(), String> {
    match level {
        None => Ok(()),
        #[cfg(target_arch = "x86_64")]
        Some("x86-64-v3") => missing(&V3),
        // An arm64 package is recorded `cpu: "arm64"`; an x86-64 one copied to this host, or an
        // arm64 one copied to an x86-64 host, is refused by name here (docs/13 §4.6).
        #[cfg(not(target_arch = "x86_64"))]
        Some("arm64") => Ok(()),
        Some(other) => Err(format!(
            "this package was built for {other} CPUs, which this psxrs does not know: build it again"
        )),
    }
}

#[cfg(target_arch = "x86_64")]
fn missing(features: &[Feature]) -> Result<(), String> {
    let absent: Vec<&str> = features
        .iter()
        .filter(|(_, present)| !present())
        .map(|(name, _)| *name)
        .collect();
    if absent.is_empty() {
        return Ok(());
    }
    Err(format!(
        "this package was built for x86-64-v3 CPUs (AVX2, BMI2, FMA: Intel Haswell or AMD \
         Excavator and later), and this CPU lacks {}: build the game again on this machine",
        absent.join(", ")
    ))
}

#[cfg(test)]
#[path = "tests/cpu_level.rs"]
mod tests;
