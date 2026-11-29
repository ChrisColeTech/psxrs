# 03 - Launcher contract

**Status: not written yet.** `psxrs-build` speaks the nxrs launcher contract v2 shape (`build <source>
--outdir … -o … --machine`, `contract`, `doctor`, `@progress`, `@result`; the nxrs reference is
`D:\Projects\RecompLauncherEngine\docs\LAUNCHER_CONTRACT.md:97-161`). This document is written at **X10**,
the launcher-integration wave (docs/01-PLAN.md §2), when the verbs and their lines are real.

Until then, the CLI's own conventions already hold (docs/00 §2): exit codes 0 ok, 1 failed, 2 bad
arguments; every printed sentence lives in `crates/build/src/constants/words.rs`; a failure names the file,
the offset and the field. `psxrs-build contract` refuses honestly until this document exists.

What X10 must specify here, from the nxrs contract and docs/02 §6.2:

- the verbs the launcher drives (`info`, `build`, `doctor`, `contract`, `show` as a developer verb only);
- the progress lines (`@progress`, `@result`) and their exact formats;
- where builds land (`<name>.exe` + data folder) and how a source kind routes to psxrs;
- the second-engine discovery (`PSXRS_BUILD`, a Settings entry, or `psxrs-engine\` beside the launcher);
- Web absent, with its reason, from the first build.
