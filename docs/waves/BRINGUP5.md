# W-BRINGUP5 - PS5 per-title bring-up with the fix loop

Wave agent doc (docs/04 sections 3-5). Branch `wave-bringup5`, worktree
`D:\Projects\psxrs-bringup5`, base `9b92221`.

Sources, per the owner's direction ("add this initial run as a wave and let's see how far we get;
add follow-up waves as needed"): every PS5 title present under `E:\Games\PS5` at run time. The set
is enumerated from the folder contents each session; no title list is hardcoded here, in code, or
in any command. A title may be present as a folder dump (plain, or the dump-tool layout `app0` +
`sce_sys` + `source`) and as a `\x7FFIH` package; each readable root is censused. The sources are
read-only: nothing is written into them, and the owner's `psxrs.ini` and `run.log` beside them are
left alone. Folders of other projects in the same directory (`GTA6-Kyty*`) are not psxrs sources
and are skipped by their bytes (no `param.json`/`param.sfo` layout psxrs reads) or by the session.
Runtime evidence lands under `target/` (ignored) and as command transcripts in
`docs/waves/evidence/`.

## Goal

The W-BRINGUP loop on PS5: find out how far a PS5 title's startup gets on the shared HLE, fix what
is small and well-defined in-wave, and name what needs its own wave (PS5-only libraries, AGC,
RDNA shaders, structural items) with scope and evidence. This is an initial run: the deliverable
is the measured boundary and the proposed follow-up waves, not a flip.

## Method (binding; docs/04 section 4 verification tiers, the owner's W-BRINGUP direction)

1. **Census and static diff first.** Each source root's import inventory, by library and NID,
   against the `os` registry as it is after W-BRINGUP: how many of the 736 unresolved NIDs
   (ledger G3) are covered, and what the rest are by library. `psxrs-build bringup <source>` is
   the tool; it is extended where a PS5 source needs it.
2. **Implement in batches without game runs.** Small, well-defined functions first: kernel,
   libc/POSIX, threads, time, and the PS5 forms of calls the registry already has. Each does the
   caller-visible work, has unit tests with mock `Args`, and records its provenance
   (`console-sourced` / `reference-matched` with the reference path and line) in this doc. Facts
   come from the rps5e, AnyPS5, shadPS4Plus and PS4Recomp clones under `D:\Projects`; no code is
   transcribed (docs/02 section 2.8).
3. **Then build and run.** The lift backend first, through `psxrs-build build`'s scheduler at
   Below Normal with a `--jobs` cap and a memory watchdog (the title is about 5.2 M instructions;
   other waves are building on the same machine). Every instruction the translator refuses is
   named, the crypto gaps (AES-NI, VAES, SHA-NI, PCLMULQDQ, VPCLMULQDQ; 2,708 sites at W-L2)
   included, and lowered with tests. Then one run at a time, GPU 1, to see how far startup gets;
   what the run exposes is fixed in source with a test that fails before and passes after.
4. **Name what needs its own wave.** Written below as proposed follow-up waves; the lead owns the
   ledger.
5. Full gate (`cargo fmt --all -- --check`, workspace clippy `-D warnings`, `cargo test`) before
   each report and at commit boundaries.

## Sharing `crates/os` with W-X6 and W-X78

Three waves add to `crates/os` at once. This wave's HLE lives in new files, one concern per file;
the only lines it touches in shared files are registration lines (`lib.rs` `mod` lines, the
`register_*` call list). `main` is merged into `wave-bringup5` often. Another wave's files are not
edited beyond such lines.

## Expected files

- `docs/waves/BRINGUP5.md`: this doc; `docs/waves/evidence/bringup5-*.txt`: transcripts.
- `crates/build/src/cli/bringup.rs` (and a sibling file if it grows): PS5 names in the diff.
- `crates/os/data/ps5_nid_names.tsv` or an extension of the existing name table: PS5 NID names,
  checked byte-equal against the pinned rps5e merged exports.
- `crates/os/src/ps5_*.rs` / `startup_*.rs` (new files only): the batches, with
  `crates/os/tests/*_queries.rs`.
- `crates/translator/src/*` (new files for new lowering families) with `crates/translator/tests/`.
- Whatever the first run exposes in `loader`, `relinker`, `build/src/lift`.

## Verification

1. The static diff of every enumerated root is recorded below, before and after each batch.
2. Unit tests cover every implemented function's caller-visible behavior, malformed arguments
   included; default `cargo test` stays seconds-fast.
3. The lift build's outcome is recorded: functions, instructions, chunks, wall time, peak memory,
   refused instructions by name.
4. The real run's boundary is recorded by library, NID and name, with the import count before it.
5. Runs end by themselves or are closed by PID; no owned process remains.

## Limits

No AGC, PM4, Vulkan, shader, audio, pad, movie, save or gameplay claim. A boundary inside a
PS5-only subsystem is recorded and proposed as a wave, not worked around.

## Decisions (owner away; docs/04 section 6)

Recorded as they are made, each with the sources checked.

1. **PS5 names live in a data table generated from the reference's export table and verified
   by hashing.** `crates/os/data/ps5_nid_names.tsv` was produced by joining the missing NIDs
   with rps5e's `merged_exports.tsv` in the shell (a data file, not source); every row is then
   checked by `nid_name_hashes.rs` against the NID scheme itself, which is independent of the
   reference. Sources: docs/00 section 2 (data tables are data files), W-BRINGUP's method 5.
2. **Crypto lowerings are portable C**, not host intrinsics (see Batches). Sources: the wasm
   lane in docs/01; SHA-NI's absence from many x86-64-v3 hosts.
3. **`mwaitx` ends its wait at once; `lar` is a run-time trap; flushes and prefetches emit
   nothing.** Sources: AMD's and Intel's manuals (a monitor wait may end for unseen reasons);
   docs/02 section 2.11 (AnyPS5 replaces the flushes with NOPs).
4. **The oversized output is split at the link** (see Build and run), keeping the object cache
   valid. Sources: the PE format's limits; the chunk function lists already known at
   generation.
5. **The PS5 memory budget comes from `param.json` through `package`**, so nothing in `build`
   names a console (docs/00 section 1). A PS5 package source is refused by name there.
6. **The build was restarted three times for tool changes** (loader fix, lowerings, split link,
   the merge of `main`) rather than left to finish on a stale tool: each restart costs four
   minutes of load and generation plus the compile already done.
7. **This wave did not build or run a PS4 title.** The DUMPS sources belong to W-X6/W-X8 now
   (docs/04 section 2); the changes that touch every title (the bounds index, the empty-TLS
   rule, the link split's single-image path, the new lowerings) are covered by tests, and a
   DUMPS rebuild on the merged `main` is the lead's check at acceptance.

## Static diff

Enumerated on 2026-11-30: one title, PPSA38500 (Grand Theft Auto VI 01.002.001), as a dump-tool
folder and as a `\x7FFIH` package (X2 recorded their executables as byte-identical; the folder
is the root diffed and built here). `psxrs-build bringup <folder>`, 27 s:

- 3 executables (`eboot.bin`, `sce_module/libc.prx`, `sce_module/libSceNpCppWebApi.prx`), 948
  imports, **736 unresolved NIDs** counted per requester (ledger G3), which are **672 unique
  `(library, NID)` pairs**; zero unknown library ids.
- The verb now prints the unique pair count and how many the registry covers, and names PS5
  imports from `crates/os/data/ps5_nid_names.tsv` (516 rows: the 515 missing names taken from
  rps5e's `merged_exports.tsv` and `sceKernelHasTrinityMode` from its `kernel_ext.rs:1216`).
  Every row is verified by the NID scheme itself: `os/tests/nid_name_hashes.rs` hashes each name
  (SHA-1 of the name and the fixed suffix) and compares it with the row's NID.

| Point | Registry entries | Covered of 672 | Missing |
|---|---|---|---|
| base `9b92221` (after W-BRINGUP, W-X8 milestone 1) | 268 | 156 | 516 |
| after batch 1 | 300 | 181 | 491 |
| after batch 2 | 302 | 183 | 489 |
| after batch 3 and the merge of `main` (W-X6 milestone 1, W-X8 pad/saves/Ngs2) | 379 | 206 | 466 |
| after batch 4 (libSceRtc conversions; rerun 22:07) | 384 | 211 | 461 |

What W-BRINGUP's PS4 work already covers: 156 pairs, almost all libkernel/libScePosix (threads,
mutexes, conditions, rwlocks, event flags, semaphores, event queues, TLS, time, files, direct and
flexible memory, process queries), libSceRtc (10), SystemService (6), UserService (7),
AudioOut (5), AppContent (3), Sysmodule (3).

The 491 still missing, by owner (library: missing count):

| Group | Libraries | Missing | Owner |
|---|---|---|---|
| PS5 graphics | libSceAgc 78, libSceAgcDriver 6, libSceVideoOut 17, libScePsml_mfsr2 9 (the PSSR/MFSR upscaler) | 110 | proposed W-AGC (VideoOut shared with W-X6) |
| PS5 memory and file loader | libSceAmpr 20 (AMM maps, APR file reads), and libkernel's `sceKernelApr*` 6 | 26 | proposed W-AMPR |
| kernel memory | `sceKernelAllocateMainDirectMemory`, `MapDirectMemory2`, `ReserveVirtualRange`, `VirtualQuery`, `Mprotect`, `Mtypeprotect`, `Munmap`, `ReleaseDirectMemory`, `Mlock` | 9 | proposed W-MEM5 (needs backend unmap/protect; G14) |
| kernel files (writable mount) | `sceKernelMkdir`, `Rename`, `Unlink`/`unlink`, `Rmdir`/`rmdir`, `Truncate`, `Pwrite`, `Chmod`, `Utimes`, `Getdents` | 12 | W-X8's saves slice / a writable mount |
| kernel, small | `getargc`, `getargv`, `signal`, `getrusage`, `scePthreadAttrSetguardsize`, `AttrGetstackaddr`, `Getname`, `MutexTimedlock`, `RwlockTimedrdlock/wrlock`, `pthread_get/setschedparam`, time conversions, module unwind info, `__elf_phdr_match_addr`, `__pthread_cxa_finalize`, `sceKernelDebugWriteCppExceptionInfo` | 22 | this wave's batches, as reached |
| audio | libSceAudioOut2 19, libSceAudioOut 1, libSceAjm 13, libSceAcm 6 (convolution/FFT), libSceVoice 3 | 42 | W-X8 (AudioOut2/Ajm/Acm are PS5 forms) |
| movies | libSceAvPlayer 15 | 15 | W-X8 |
| input | libScePad 11 | 11 | W-X8 |
| saves | libSceSaveData_native 17, SaveDataDialog 4 | 21 | W-X8 |
| network and PSN | libSceNet 12, libScePosix sockets 11, NetCtl 5, Http 3, Http2 1, Ssl 2, NpManager 16, NpWebApi2 15, NpUniversalDataSystem 14, NpEntitlementAccess 9, NpTrophy2 8, NpCommerce 7, NpAuth 6, NpGameIntent 4 | 113 | proposed W-NET5/W-NP5 (offline answers) |
| data and text | libSceJson2 43, libSceFont 2, libSceRtc 5, libSceRandom 0 (done) | 50 | Json2 its own slice; Rtc this wave |
| system dialogs and services | MsgDialog 5, ImeDialog 5, Ime 3, SigninDialog 4, WebBrowserDialog 6, Share 7, SharePlay 2, GameLiveStreaming 2, TextToSpeech2 7, ContentDelete/Export/Search 6, Coredump 6, AppContent 8, Sysmodule 1, LibcInternalExt 2 | 64 | small answers, as reached |

## Batches

All in new files (`crates/os/src/ps5_*.rs`), registered through `ps5_hle.rs`: `register` from
`register_startup` (one line added to `startup_hle.rs`), and the public `os::register_ps5`
for the families that need the run's module table or the file family (called last by `lift-run`
and by the `bringup` verb). A PS4 title never imports these NIDs, so they are registered for
every run.

### Batch 1 (commit `8db98ef`): 25 pairs, 32 registry entries

| Function(s) | Behavior | Provenance | Test |
|---|---|---|---|
| `sceSystemServiceGetNoticeScreenSkipFlag` / `Set...` / `DisableNoticeScreenSkipFlagAutoSet` | a process flag, false until Set (no arguments) sets it; Get writes one byte, null is `0x80a10003` | reference-matched: AnyPS5 `libSceSystemService/Export.cpp:337,453-463,671-674`; rps5e `system_service.rs:129-135,501` | `ps5_service_queries.rs` |
| `sceSystemServicePowerTick` | 0: no console idle timer exists on the host | reference-matched: AnyPS5 `Export.cpp:650-652`, rps5e `system_service.rs:512` | same |
| `sceSystemServiceGetHdrToneMapLuminance` | three floats 80 / 1000 / 0 nits; null is the parameter error | reference-matched: rps5e `system_service.rs:217-228` | same |
| `sceUserServiceGetAccessibility{ChatTranscription, PressAndHoldDelay, ZoomEnabled, ZoomFollowFocus}` = 0, `{TriggerEffect, Vibration}` = 1, `GetAgeLevel` = 9 | pointer checked before the user (`0x80960005`), a user other than the signed-in one `0x80960009` | reference-matched: rps5e `user_service.rs:209-234,361-368` | same |
| `sceUserServiceGetGamePresets` | the caller's size (0 or over 40 = 40, at least 8) cleared, first field 40 | reference-matched: rps5e `user_service.rs:64-65,184-207` | same |
| `sceRandomGetRandomNumber` | up to 64 bytes from `BCryptGenRandom` (system-preferred RNG; `services/platform/random.rs`); null or over 64 is `0x817c0016` | reference-matched: rps5e `misc_services.rs:18-19,35-53` | same (two draws differ, bounds, zero size) |
| `sceKernelHasTrinityMode`, `sceKernelIsTrinityMode` | 0: a base PS5, not a Pro | reference-matched: rps5e `kernel_ext.rs:59-61,1215-1216` | same |
| `_sceKernelRtldThreadAtexitIncrement` / `Decrement` | 0 inside a loaded module, -1 outside every module; Decrement always 0 | console-sourced through rps5e `modules.rs:846-864` ("measured on hardware") | same |
| `sceKernelSyncOnAddressWait` / `Wake` | futex-style wait on a 32-bit word: returns at once when the word differs, sleeps in a per-word queue, ETIMEDOUT `0x8002003c`, wakes oldest first (`INT_MAX` = all), a changed word releases without a wake, lifecycle stop breaks it | reference-matched: rps5e `sync/sync_on_address.rs:132-214,231-234`, `sync/mod.rs:127-133`; own queue because the HLE has no direct view of lift memory | `ps5_sync_on_address_queries.rs` (5) |
| `_open`, `_read`, `_close`, `lseek`, `stat`, `_nanosleep` (libkernel and libScePosix) | run the registered `sceKernel*` function; `0x80020000 \| errno` becomes -1 with the thread's errno | reference-matched: rps5e `filesystem.rs:4994-5028`, `kernel.rs:732` | `ps5_posix_file_queries.rs` |

Not implemented in this batch although small, with the reason (each fails by name if reached):
`sceKernelDebugWriteCppExceptionInfo` and `__pthread_cxa_finalize` (rps5e answers 0 without
doing anything: no defensible behavior recorded); `getargc`/`getargv` (the lift runner builds
`argv` on the guest stack but does not tell the HLE where: needs a manifest field);
`scePthreadGetname`, `AttrGetstackaddr`, `AttrSetguardsize` and the timed locks (thread and lock
records live in files W-BRINGUP owns; done when reached); the libSceRtc conversions (`GetTime_t`,
`SetTime_t`, RFC 3339 format/parse, `GetCurrentClock`).

### Crypto instruction lowerings (commit `8db98ef`)

W-L2 left 2,708 sites in named gaps (by linear sweep: `aesenc` 559, `aesenclast` 43, `aesdec`
182, `aesdeclast` 14, `aeskeygenassist` 31, `vaesenc` 962, `vaesenclast` 74, `vaesimc` 13,
`pclmulqdq` 171, `vpclmulqdq` 435, `sha256rnds2` 128, `sha256msg1` 48, `sha256msg2` 48). All
are lowered now, with the SHA-1 forms and `aesimc`, which the title does not use:

- `translator/src/simd_crypto.rs` reads the operand forms (legacy two-operand, VEX
  three-operand, 128- and 256-bit, memory sources, immediates, implicit XMM0);
  `c_crypto.rs` holds the runtime C, written portably (no host intrinsic: SHA-NI is absent from
  many hosts, and the wasm lane needs the same code). The S-box is computed in Rust from its
  definition (GF(2^8) inverse and affine map) and emitted as a table with its inverse.
- Decision (owner away, docs/04 section 6): portable C first; a host-intrinsic fast path behind
  a CPU check is a later optimization if a profile asks for it (RPF archive decryption may).
- Tests: `translator/tests/crypto_lowerings.rs` (default: every form's emitted call, the
  FIPS-197 S-box entries, the inverse table); `translator/tests/executed_crypto.rs` (opt-in,
  `PSXRS_LIFT_PROBE`): the lifted fixture (`tests/data/crypto_fixture.s`, assembled with
  llvm-mingw's clang into `crypto_fixture.bin`) against the host CPU's own instructions through
  the compiler intrinsics: 23 outputs, 2,000 random inputs, every byte equal on first run.
  The portable helpers never use the host extensions, so the host is an independent oracle.
- `census_gate.rs` (opt-in `PSXRS_L2_CENSUS`) now expects no named gap in GTA VI.

### Batch 2 (commit `144c8db`)

| Function(s) | Behavior | Provenance | Test |
|---|---|---|---|
| `sceKernelAllocateMainDirectMemory(length, alignment, type, *out)` | null output EINVAL; else `sceKernelAllocateDirectMemory` over the whole direct range, through the registered function (one allocator) | reference-matched: rps5e `memory.rs:2668-2680` | `ps5_direct_memory_queries.rs` |
| `sceKernelMapDirectMemory2(*inout, length, type, prot, flags, physical, alignment)` | flags as u32 below `0x1000000`, alignment 0 or a power of two 16 KiB..1 GiB (seventh argument, on the stack), else EINVAL first; then `sceKernelMapDirectMemory` | console-sourced through rps5e `memory.rs:2759-2777` (libkernel 13.42's checks) | same |
| the title's memory budget | a source with `param.json`: 13,824 MiB of title memory, flexible = `kernel.flexibleMemorySize` (GTA VI: 312,475,648) or 1 GiB, direct = the rest; `lift-run` uses it before the PS4 process-parameter formula; a `\x7FFIH` package source is refused by name here | reference-matched: rps5e `memory.rs:35-47,104-113` | `package/tests/memory_budget_tests.rs` (4) |

Registry after batch 2: 302 entries; GTA VI 183 of 672 covered, 489 missing.

### Batch 3 (commit `029f318`)

`getargc()` / `getargv()` (the eboot imports both): the count and the address of the argument
vector the process was started with. The lift runner builds `{1, "eboot.bin", 0, 0}` at the
bottom of the main stack area; `build/src/constants/guest.rs` names that address, `lift-run`
registers it through `os::register_process_arguments`, and `lift/tests/runner.rs` checks that
the runner's source still builds the block where the constants say. reference-matched: rps5e
`kernel_ext.rs:131-140,1252-1253`. Test: `ps5_service_queries.rs`.

### Batch 4 (session 2, while build 9/10 compiled): the libSceRtc conversions, 5 pairs

The one batch of session 2 (the lead's scope: one batch, then the link and the first run).
`ps5_rtc.rs` (the five calls), `ps5_rtc_rfc3339.rs` (format and parse as pure functions over a
tick), `ps5_rtc_scan.rs` (the C `%hu` / `%02d` scans); the calendar is W-BRINGUP's
`startup_rtc_calendar` (read, not edited).

| Function(s) | Behavior | Provenance | Test |
|---|---|---|---|
| `sceRtcGetCurrentClock(*dateTime, zoneMinutes)` | now moved by the zone (an `int`); null is `0x7ffef9fe`; a result outside years 1..=9999 is `0x80b50003` and writes nothing | reference-matched: rps5e `ps5hle/src/rtc.rs:459-467,396-401` | `ps5_rtc_queries.rs` |
| `sceRtcGetTime_t(*dateTime, *time)` / `sceRtcSetTime_t(*dateTime, time)` | the checked date-time as seconds from 1970 (0 before it), and back; nulls `0x80b50002`; a bad field is `sceRtcCheckValid`'s code and writes nothing; a negative time, one whose tick overflows, or one past year 9999 is `0x80b50003` | reference-matched: rps5e `rtc.rs:582-591,731-750` | same |
| `sceRtcFormatRFC3339(*text, *utcTick, zoneMinutes)` | `YYYY-MM-DDThh:mm:ss.cc` (hundredths) and `Z` or `+hh:mm`/`-hh:mm`, at most 31 characters and the terminator; a null tick is now; a local time before year 1 or after 9999 is `0x80b50003` with the text untouched | reference-matched: rps5e `rtc.rs:771-797,979-1002` | same |
| `sceRtcParseRFC3339(*utcTick, *text)` | six `%hu` fields with `-`,`-`,`T`,`:`,`:`, an optional fraction (six digits count), the date-time checked, then `Z`/end or a signed `hh:mm`; the local tick is stored before the zone is read, so a bad zone returns `0x80b50003` with the local tick written; up to 4096 bytes of text | reference-matched: rps5e `rtc.rs:823-893,905-976,1005-1021` | same, and `ps5_rtc_scan.rs`'s unit tests |

Registry after batch 4: 384 entries; GTA VI 211 of 672 covered, 461 missing (rerun below).

### The diff names who asks

`psxrs-build bringup` now ends each `missing nid:` line with the executables that import the
pair. For this title that shows libc.prx's own missing set is not a startup set (file
maintenance, the unwinder's module queries, timed locks, `signal`): its startup surface is
covered by W-BRINGUP's PS4 work. The eboot's missing kernel set is memory (reserve, query,
protect, release), the APR file loader, sockets and two thread-attribute calls.

### Merge of `main` (commit `14b0835`)

`main` had moved by 140 files (W-X6 milestone 1: VideoOut, the run inside the player's process;
W-X8: pad, saves, Ngs2, writable mounts). The only conflicts were registration lines
(`os/lib.rs` module and export lists, the `ps5_hle::register` line in `startup_hle.rs`). Gate
after the merge: fmt, clippy, 575 tests. The merge changes the generated C (two more
jump-table forms in the loader) and the runner (a `BASE` request), so the game build was
restarted on the merged tool rather than finished on the old one.

## Build and run

Every build ran through `psxrs-build build <folder> --backend lift --outdir
target\bringup5-lift-gta --jobs N` at Below Normal, from a copy of the tool under
`target\b5-tools\` (so the workspace can be rebuilt meanwhile), under a watchdog that stops the
whole process tree above 70 GB or below 12 GB of free memory.

### What the first builds stopped on (each fixed in source, with a test that failed before)

| # | Stop | Cause | Fix |
|---|---|---|---|
| 1 | no output after 10 minutes of one busy thread (stopped by PID) | **a quadratic scan in the loader.** `analysis::bounds::function_bounds` looked through every unwind record and every symbol for every root, and `cross_jumps::split` calls it once per round; `demand_end` did the same per demand root. Unnoticed on PS4 titles (28,000-45,000 roots); this title has 325,019 strong functions | `bounds::Extents`: the records indexed once (exact starts in a map; ranges sorted by start with a running greatest end for the enclosing-range query). `loader/src/analysis/tests/bounds.rs`: the index against a scan of every record on overlapping, nested, repeated-start and empty records, and a scale test (150,000 records and roots under 5 s; measured on the base commit in a scratch copy: **99.5 s** in release, the new code well under a second in debug). The load stage is now about 130 s for the three executables |
| 2 | `TLS at 0x1340, alignment: 0` (127 s) | `sce_module/libSceNpCppWebApi.prx` has a PT_TLS header with every field 0: a module without TLS. The relinker gave it a TLS block and refused the alignment (0x1340 is the main executable's TLS size before it) | `relinker/src/layout.rs`: a PT_TLS of no size is no TLS block (rps5e `ps5core/src/lib.rs:564-572` does the same). `relinker/tests/empty_tls.rs` (the empty-header test failed on the base commit with this error; a sized block with alignment 0 is still refused) |
| 3 | `unsupported lift instructions: records=26 sites=34727` | the integer side of a Zen 2 build, never censused (W-L2's gate counted vector and x87 instructions only): BMI2 `shlx` 16,435, `mulx` 4,890, `shrx` 3,640, `rorx` 2,468, `bzhi` 1,545, `pext` 626, `sarx` 74; ADX `adcx` 1,374, `adox` 1,237; `clzero` 2,278; `prefetcht1` 136, `clwb` 10, `prefetchw` 5, `clflush` 1; `monitorx` 3, `mwaitx` 2; `lar` 1; x87 `ffree` 1, `ficomp` 1 | `translator/src/lower_bmi2.rs` (BMI2 with `pdep`, ADX: one flag in, the same flag out, every other flag kept) and `lower_cache.rs` (hints and flushes emit nothing; `clzero` zeroes the 64-byte line holding rax; `mwaitx` ends its wait at once after a `pause`, inside its contract; `lar` is the named run-time trap; `ffree`, `ficom`, `ficomp`). Tests: `bmi2_lowerings.rs` (default, emitted code) and `executed_bmi2.rs` (opt-in): **the same code bytes run on the host CPU from executable memory** and compared with the lifted run, 37 fields (values, the flags each instruction defines, x87 condition codes, top and tag word), 2,000 random inputs, all equal. `clzero` is AMD-only, so the host copy has it replaced by NOPs and the harness zeroes the line as AMD's manual defines it |

With the crypto lowerings (above) no instruction of a strong function is refused: **325,019 strong
functions, 34,598,255 instructions** (1,532 weak functions / 35,764 instructions excluded). The
brief's "about 5.2 M instructions" is W-L2's count of vector and x87 instructions only; the whole
title is 6.6 times that, seven times Gravity Rush 2 (4,958,920).

### The output does not fit one Windows image (fixed in-wave, commit `6157367`)

Build 6 generated **3.3 GB of C in 2,233 chunks** (plus the 22.5 MB dispatch table: about
365,000 functions with the demand roots), against Gravity Rush 2's 251 chunks and 458 MB image.
At the DUMPS titles' density (about 92 image bytes per guest instruction) the image would be
about 3.2 GB. A PE image cannot pass 2 GiB (32-bit relative references; the format's own limit
is 4 GiB) and a DLL exports at most 65,535 symbols, so no single `lift-image.exe` can hold this
title, whatever the compiler does.

Decision (owner away, docs/04 section 6): split at the link, not in the emitter. The generated
C, the objects (and so the object cache) and the runner stay exactly as they are; when the
chunk objects exceed 1 GiB the link produces `lift-part-NN.dll` files beside `lift-image.exe`:

- `lift/toolchain/parts.rs` (pure): consecutive chunk objects per part, at most 512 MiB of
  objects and 60,000 exported functions; nothing when everything fits one image, so the PS4
  titles link as before.
- `lift/toolchain/split_link.rs`: every part's exports are known before anything is linked
  (the chunks' function lists), so the import libraries are made first from `.def` files with
  `llvm-dlltool` and the circular references (part to part, part to the executable's
  `lx_dispatch` / `lx_host_import` / `lx_trace_instruction`, executable to every function for
  the dispatch table) need one pass. Calls across images go through the linker's import thunks;
  the Windows loader binds everything when the program starts.
- Tests: `lift/tests/parts.rs` (3, default) and `lift/tests/split_link.rs` (opt-in
  `PSXRS_LIFT_PROBE`): a program linked as two parts and an executable with calls in all three
  directions runs and computes the expected sum.

Not rejected, just later: emitting far calls through a table (no export table, faster start)
if the loader's binding of some 365,000 imports by name proves slow.

### The lift guest window (fixed in-wave, commit `7697b09`)

Found by reading the runner before the first run, not by a crash: the window was 16 GiB with
thread-local blocks from `0x200000000` at a 16 MiB stride for up to 64 threads, the host-data
page at `0x210000000` and the map area from `0x220000000` to the stacks at `0x300000000`.
Thread 17's block is the host-data page, thread 33's the start of the map area, and the map
area holds 3.5 GiB. No PS4 title had reached 17 threads; this title has 13,824 MiB of memory to
map and a job system. Now (`lift/runner_c.rs`, `runner_transport_c.rs`): 256 GiB reserved
(address space only), host data at `0x1f0000000` below the TLS area, 256 TLS blocks up to
`0x300000000`, 256 stacks up to `0x700000000`, and the map area from `LX_MAP` `0x800000000` to
the end of the window. `lift/tests/runner.rs::the_guest_regions_do_not_overlap` reads the
runner's own constants and checks the regions for every admitted thread (on the old constants
host data lies inside the TLS area and there is no map base to read). The synthetic lift
build-and-run probe (`cli_tests.rs`, `PSXRS_LIFT_PROBE`) runs on the new layout.

This is the smallest change that lets a PS5 run start; unmap, protect, query and reserve are
still W-MEM5's (proposed below).

### A PS4 title on this branch (the lead's check before merging, 21:42-21:55)

The lead lent Burst Re:Newal (CUSA11712, folder) for one build and run, because the bounds
index, the empty-TLS rule, the link path, the runtime header and the guest window touch every
title. `psxrs-build build <folder> --backend lift --outdir target\bringup5-lift-burst --jobs 8`
at Below Normal while the GTA VI build compiled: exit 0, 62 units (62 cache misses: the header
changed), one image of 134,996,480 bytes (the single-image link path). `lift-run` with
`PSXRS_X5_CONTINUE=1`: 1,235 imports in 3 s, `sceVideoOutOpen` at import 807 answering handle
1, five VideoOut and ten libSceNgs2 calls, mappings from `0x800000000` (the new map area),
stacks at `0x3001ff...`; it stops by name at W-X8's own gap, `sceNgs2VoiceControl: parameter
0x6 on a Mastering voice`, the only failed import of the run. Past `sceVideoOutOpen` and inside
Ngs2, as `main` is recorded to reach.

### The source drive dropped off the bus

At 20:46:03 (system log: `disk` event 51 on four disks at once, then re-enumeration) the USB
enclosure that holds `E:` disconnected for five minutes while build 4 was reading the
executables; `E:` came back at 20:51:16 by itself (the log shows an earlier re-mount at 20:26).
Nothing was written to it at any time. The build was restarted when it returned. A build needs
the source for its first two minutes only (the executables are read whole); a run needs it
throughout (`/app0`).

### Build 9 lost its compilers (session 2, 21:59)

Build 9 stopped making progress at 572 of 2,234 units. Between 21:59:35 (the last
`@progress` line) and 22:00:04 (the watchdog's next line: `compilers 0`, down from 39) every
`clang.exe` driver the build had started was gone, while four of their `clang-23.exe`
children were still compiling (three started at 21:28:00, the title's three largest units,
and one at 21:59:13), each with a parent PID that no longer existed. No `clang.exe` process
was left on the machine at all; nothing in this session stops a process by name, the source
drive was present, memory was at 85 GB free, and the system and application logs of those
minutes hold no event about a compiler. `psxrs-build` itself was alive with five threads:
the main thread and four workers waiting on the orphans' output pipes.

The scheduler had latched the first failure, so the build could only end in an error once
the orphans did. They were stopped by PID (each checked by its command line to be a unit of
this build's stage folder), and the build then ended by itself: `exit 1 secs 2286`, with
`compile ...\generated\chunk_01507.c failed:` and an empty diagnostic, which is what a driver
ended from outside leaves. Not a psxrs fault and not diagnosed as one. The 34 minutes the
three largest units had run are lost (an object enters the cache only when its driver
exits 0).

**Build 10**, the same tool copy and command, was started at 22:02:44 under the same
watchdog (`%TEMP%\b5-build10.status`, `.err`, `.out`); the cache gives it build 9's
objects.

Side finding for the issue list (seen in a run): something on this machine ended every
`clang.exe` at once at about 21:59:40 on 2026-11-30. If another session stops compilers by
image name, every lift build running at that moment fails.

### The first link and the first run (session 2, 2026-12-01)

**Builds 10 and 11.** Build 10 lost its compilers the same way at 23:27:44 (2,017 units done,
`chunk_01795.c failed:` with an empty diagnostic). The lead's reading: the harness ends the
process tree of a tool call when an agent turn ends, and both builds were descendants of
one. Build 11 was stopped by PID 35 s into its load for the same reason. **Build 12** was
started outside any tool call's tree (`Win32_Process.Create`, parent `WmiPrvSE`) at 00:25:42
and ended `exit 0` at 01:47:36.

**Link: passed first time, no change needed.** Build 12's manifest: load 110.7 s, translate
36.5 s, generate 55.8 s, compile 4,696 s (2,017 cache hits, 217 misses), **link 9.9 s**,
total 4,909 s, peak tree 9.7 GB. Eight parts and the executable:

| File | Bytes |
|---|---|
| `lift-part-00.dll` .. `07` | 515,431,936; 517,508,096; 402,423,808; 307,568,128; 520,525,312; 518,380,032; 277,386,240; 61,409,280 (3.12 GB) |
| `lift-image.exe` | 45,632,000 (sha256 `d1c3d654...4bf142`) |

325,807 exported functions over the eight parts (59,450 in the fullest); no part near 2 GiB.
Side finding: the 217 compiles ran **one at a time** for 78 minutes (the watchdog saw one
`clang` and one `clang-23` from t=341 s to the end, free memory 88 GB, `--jobs 22`); the
only difference from builds 9-11 is the WMI launch, so the scheduler's memory probe or
`confine_children` behaves differently there. Not investigated.

**Run 1** (`lift-run target\bringup5-lift-gta`, `PSXRS_X5_CONTINUE=1`,
`PSXRS_X5_IMPORT_TRACE=1`, Below Normal, detached, watchdog; source drive present):

- **Start time: under a second.** `lift-run` started 01:48:25.155; the first import line was
  on stderr by 01:48:25.957 (500 ms poll), the process had exited by 01:48:26.2. That
  includes hashing the executable and the Windows loader mapping 3.1 GB of parts and binding
  their imports. The feared slow start (365,000 imports by name) does not exist.
- **Imports made: 19**, all answered `Ok`: `_sceKernelSetThreadDtors`,
  `_sceKernelSetThreadAtexitCount`, `_sceKernelSetThreadAtexitReport`,
  `sceKernelGetProcParam` (2), `_sceKernelRtldSetApplicationHeapAPI`,
  `sceKernelGetSanitizerNewReplaceExternal`, `sceLibcHeapGetTraceInfo`, then
  `pthread_mutex_lock` / `unlock` (4 each) and `pthread_cond_broadcast` (2) from libc.prx
  (inside `_init_env`, which the eboot calls through its import thunk at `0x148f664f0`),
  with `sceKernelHasTrinityMode` called from eboot code at `0x1441c66db` in between.
- **The stop: `lift-image` exit 1, `DONE 1 0 0 0 1441c5944 6 ...`**: the main thread reached
  guest address `0x1441c5944`, which is not lifted code. Run 2 (the same run with
  `PSXRS_LIFT_DYNAMIC_TRACE=1`, same 19 imports) names the transfer:
  `lift dynamic unsupported thread=1 target=1441c5944 source=1441c5942 kind=4`. Kind 4 is a
  **direct `jmp`** (`translator/src/emit_flow.rs::jump`): the instruction at `0x1441c5942`
  inside `f_1441c5820` (eboot.bin, the function that calls `sceKernelHasTrinityMode`) jumps
  two bytes ahead to `0x1441c5944` (`48 83 3d ...`, a `cmp qword [rip+..],0`), and the
  loader's decoded function does not contain that instruction although it contains later
  ones (`0x1441c5bea`), and no function is rooted there (the next is `f_1441c6790`). The
  emitter then sends it to the dispatcher, which has no such case.
- **Why it needs its own wave, with the size of the class:** over the generated C of this
  build, 69,115 direct-jump sites leave their function through the dispatcher, to 21,915
  targets; **2,435 of those targets are not lifted functions** (2,376 in eboot.bin, 59 in
  libc.prx; 2,828 sites), and 2,132 of the sites target an address inside their own
  function's range. Each is a certain stop when reached. This is a loader matter
  (`analysis::cfg` / `cross_jumps` / the function bounds: a statically known jump target
  that is neither decoded into its function nor rooted), not an HLE one, and one
  `demand_roots.tsv` row per target would be 2,435 rows.
- Side finding: the `DONE` line and the `demand target=` line report
  `source=148f664f0 kind=3` (the import thunk's earlier indirect jump), not the transfer
  that stopped the run; only the dynamic trace names the real source.

**Proposed follow-up, before W-MEM5 and W-AMPR (neither is reachable until this is done):
W-CFG5**, "every statically known direct-jump target is lifted": the loader decodes a
direct jump's target into the function that jumps to it, or roots it, and the build fails
by name (or counts it in the manifest) when a direct jump's target is left unlifted, so the
class is zero at build time instead of a stop at run time. Evidence: this section; the test
is the count above going to 0 on this title and unchanged behaviour on the PS4 titles. The
translator and loader change invalidates the object cache (a full recompile, about three
hours at 20 jobs), so the build must be launched outside any agent tool call's process
tree.

## Proposed follow-up waves

The lead owns the ledger; these are proposals with scope and evidence. Order is this wave's
recommendation: nothing after the first two can be reached by a run before they exist.

| Proposed wave | Scope | Evidence |
|---|---|---|
| **W-BUILD5** (build scale) | A PS5 open-world title through the build in reasonable time and a start in reasonable time: the full compile's wall time and peak memory at this size (2,233 chunks, 3.3 GB of C; every chunk parses an 8.5 MB header of 365,000 prototypes, since `psxrs_cpu.h` carries every function's declaration), a dispatch table of 365,000 cases in one function, the loader binding some 365,000 imports by name at each start (far calls through a table would remove the export tables), and the per-site cost of the generated code (16 register stores and reloads around every call) | this wave's build numbers below; `lift/generate.rs`, `translator/src/emit_flow.rs::sync_state` |
| **W-MEM5** (PS5 address space and memory manager) | The lift runner's guest window is 16 GiB with 3.5 GiB of mapping room (`runner_c.rs`: `LX_GUEST_SIZE 0x400000000`, map area `0x220000000`..`0x300000000`) and 64 threads; a PS5 title has 13,824 MiB of title memory. A window sized for it, a real mapping table (unmap, protect, type-protect, virtual query, reserve, release: 9 libkernel imports missing, none expressible through today's `Args`, which can only map), the same on the native backend (G14) | `sceKernelReserveVirtualRange`, `VirtualQuery`, `Mprotect`, `Mtypeprotect`, `Munmap`, `ReleaseDirectMemory`, `Mlock` in the static diff; rps5e `ps5hle/memory.rs` (3,500 lines) is the reference |
| **W-AMPR** (AMM and APR) | libSceAmpr 20 and `sceKernelApr*` 6: command buffers that map and unmap memory (AMM: `MapAsPrt`, `UnmapToPrt`, `AllocatePaForPrt`, `GiveDirectMemory`, `GetVirtualAddressRanges`) and that read files by id into memory (APR: `ResolveFilepathsToIds...`, `ReadFile`, submit/wait). GTA VI ships `app0/ampr_emu.index`; its archives are read through APR. Depends on W-MEM5. The lift transport moves guest memory as hex text over a pipe (`runner_transport_c.rs` READ/WRITE), which a title reading gigabytes cannot use: a shared-memory view of the guest is part of this | static diff; rps5e `ps5hle/ampr/`; the folder's 200 GB of `.rpf` |
| **W-AGC** (PS5 graphics) | libSceAgc 78 (DCB/ACB command builders, register defaults, shader creation and fusing), libSceAgcDriver 6 (submit, resource registration), libSceVideoOut 17 (PS5 forms on W-X6's VideoOut), on W-X6's PM4 executor with the gfx10 register maps | static diff; docs/02 sections 2.9 and 2.11 |
| **W-RDNA** (PS5 shaders) | A gfx10 (RDNA2) decoder feeding W-X7's IR and SPIR-V backend | W-X7's design note (one pipeline, per-generation decoder); rps5e `ps5shader`, AnyPS5 `RdnaDecoder` |
| **W-PSML** | libScePsml_mfsr2 9 (the PSSR/MFSR upscaler: `param.json` names `psml.mfsrVersion 13.60`): contexts and dispatch packets; a pass-through or bilinear scale first | static diff |
| **W-AUDIO5** | libSceAudioOut2 19, libSceAjm 13, libSceAcm 6 (convolution reverb, FFT batches), libSceVoice 3, on W-X8's sink | static diff |
| **W-NP5** | Offline answers for the PSN and network surface: NpManager 16, NpWebApi2 15, NpUniversalDataSystem 14, NpEntitlementAccess 9, NpTrophy2 8, NpCommerce 7, NpAuth 6, NpGameIntent 4, Net 12 + sockets 11, NetCtl 5, Http/Http2/Ssl 6; and libSceJson2 43 for the bundled `libSceNpCppWebApi.prx` | static diff |
| **W-DIALOG5** | The system dialogs and small services (64 pairs: MsgDialog, Ime, SigninDialog, WebBrowserDialog, Share, TextToSpeech2, Content*, Coredump, AppContent, SaveData_native 17 + SaveDataDialog 4 with W-X8's saves) | static diff |
| side findings (rows, not waves) | W-L2's census gate counted only vector and x87 instructions, so the integer extensions were invisible until a build; `census` should count every instruction the translator refuses. `psxrs-build` gives no progress during its two-minute load. The source drive's enclosure drops off the bus under read load. `getargc`/`getargv` need the runner's `argv` address in the manifest. A `\x7FFIH` package source has no `/app0` and no memory budget (refused by name) | this doc |

## Handover (written 2026-11-30 21:40, build 9 compiling)

*Superseded on 2026-12-01 by "The first link and the first run" above: the build is linked
in `target\bringup5-lift-gta`, the run stops after 19 imports at an unlifted direct-jump
target, and nothing of this wave is running. The text below is session 1's.*

**State.** Branch `wave-bringup5`, last code commit `7697b09`, `main` merged at `14b0835`; gate
green there (fmt, clippy `-D warnings`, 578 tests). Nothing is uncommitted but this doc and the
evidence file's commit.

**What runs right now, detached from any session.** A watchdog script (in the session scratch
folder: `b5-build-watch.ps1`, a `pwsh` process) runs
`target\b5-tools\psxrs-build.exe build "E:\Games\PS5\Grand Theft Auto VI PPSA38500 v01.002.001"
--backend lift --outdir target\bringup5-lift-gta --jobs 20` at Below Normal and stops the whole
tree above 70 GB or under 12 GB free. Its files: `%TEMP%\b5-build9.status` (first line: the
`psxrs-build` PID; a line every half minute; a last line `exit <code> secs <n> peakMB <n>`),
`%TEMP%\b5-build9.err` (`@progress` lines, then the error or nothing), `%TEMP%\b5-build9.out`
(the build's summary). At 21:36 it had compiled 297 of 2,234 units at about 10 a minute:
**expect the compile to end between 00:15 and 01:00**, then the link as parts (never yet done
at this size). To stop it: `Stop-Process -Id <the PID in the status file>` (its compilers die
with it); never by image name. Compiled objects are kept in `target\psxrs-lift-cache`, so a
restart of the same tool on the same source only compiles what is missing.

**The tool copy** `target\b5-tools\psxrs-build.exe` is commit `7697b09`'s release build. A
later change to the translator or loader changes the generated C and so invalidates the cache
(the merge of `main` did); a change to `os`, `lift-run` or the runner does not (the runner only
relinks).

**Next steps, in order.**

1. When the status file ends with `exit 0`: record the build's summary (`.out`), the part
   count and sizes (`target\bringup5-lift-gta\lift-part-*.dll`, `lift-image.exe`) and the link
   time. If it ends otherwise, the `.err` file names the stage: a link failure is the split
   link's first real test (`lift/toolchain/split_link.rs`); the likely classes are a part over
   2 GiB (lower `PART_OBJECT_BYTES`), an export count over 65,535 (lower `PART_FUNCTIONS`), or
   an undefined symbol (a function the chunk lists do not carry: compare with `llvm-nm`).
2. First run, one at a time, the source drive present:
   `$env:PSXRS_X5_CONTINUE=1; $env:PSXRS_X5_IMPORT_TRACE=1;
   target\release\psxrs-build.exe lift-run target\bringup5-lift-gta 2> run.log`, with a time
   limit and a kill by PID. Watch the start time (the loader binds about 365,000 imports by
   name) and the working set. The last `import` line and the error name the boundary.
3. Fix what is small in source with a test; write the boundary into "Build and run"; keep the
   proposed-waves table in step with what the run shows (memory and AMPR are expected first).
4. Not done and owed if reached: `scePthreadGetname`, `AttrGetstackaddr`, `AttrSetguardsize`,
   the timed mutex and rwlock forms, the libSceRtc conversions (5), `signal`, `getrusage`, the
   module-unwind queries, `sceKernelDebugWriteCppExceptionInfo`, `__pthread_cxa_finalize`.

**Do not** build or run a DUMPS title from this worktree (those sources belong to W-X6/W-X8),
write into `E:\Games\PS5`, or touch `psxrs-x6` / `psxrs-x78`.
