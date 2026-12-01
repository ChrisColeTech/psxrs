//! Sony's Razor profiler, which is never attached here: the job manager's markers
//! (libSceRazorCpu) are for a capture that never runs, so they record nothing and answer 0,
//! and `sceRazorIsLoaded` (libSceGnmDriver) says it is not loaded. Neither kind has an output.
//! reference-matched: rps5e `ps5hle/razor_cpu.rs:13-15, 45-47`; shadPS4Plus
//! `razor_cpu/razor_cpu.cpp:71-84`, `gnmdriver/gnmdriver.cpp:2595-2599` ("not available in
//! retail firmware").

/// Library, NID, name, argument count, as in the family's table.
pub(super) const CALLS: [(&str, &str, &str, usize); 4] = [
    (
        "libSceRazorCpu",
        "dnEdyY4+klQ",
        "sceRazorCpuJobManagerDispatch",
        0,
    ),
    (
        "libSceRazorCpu",
        "KP+TBWGHlgs",
        "sceRazorCpuJobManagerJob",
        0,
    ),
    (
        "libSceRazorCpu",
        "9FowWFMEIM8",
        "sceRazorCpuJobManagerSequence",
        0,
    ),
    ("libSceGnmDriver", "f33OrruQYbM", "sceRazorIsLoaded", 0),
];
