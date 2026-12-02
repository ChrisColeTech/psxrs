# W-MODULES - modules a title loads while it runs

Wave agent doc (docs/04 sections 3-5). Branch `wave-modules`, worktree `D:\Projects\psxrs-pkg`,
base `6df0a1f`. Packages and dumps were only read. No title was built or run. **This document was
started after the discovery code, not before it as docs/04 section 3 says.**

A late module is one of the title's own modules outside `sce_module`. The title loads it with
`sceKernelLoadStartModule`. Samurai Maiden (CUSA35122) has 8 under `Media/`, and Gravity Rush 2
(CUSA03694) has `sysdata/libSceSecure.prx`.

## 1. Discovery

- `package/src/services/module_search.rs` reads the first 4 KiB of every file outside the startup
  set. A late module has SELF or ELF magic and is a 64-bit x86-64 file of type `0xfe18`
  (`formats/module_header.rs`). Its name does not matter. A SELF whose ELF header is further in
  is an error. The rule for `sce_module` did not change.
- A file in an update hides the base's file at the same path, whatever either one is
  (`formats/overlay.rs`, `uncovered`). In a dumped folder, `source` hides `app0` the same way.
- Two folders are left out by name. `sce_sys` has the console's files: each title checked has
  `about/right.sprx`. `fakelib` has system libraries that a repack adds. reference-matched:
  pkg-to-anyps5 `src/main.rs:727-731`. The bytes cannot tell them apart. In the Tetris package,
  `fakelib`'s `libSceAgc`, `libSceAgcDriver` and `libScePsml` are `0xfe18` modules, and their SELF
  authority ID (`3100000000000002`) is the same as the titles' own modules'. (rps5e
  `ps5elf/src/self_loader.rs:313-352` says what the ID's classes mean.)
- Late modules come after all others, so the others keep their addresses and TLS numbers. The
  native backend leaves them out, as before.

Import diffs (library and NID pairs). The startup rows are from the tool before this wave:

| Title | Modules counted | Pairs | Covered | Missing |
|---|---|---|---|---|
| Samurai Maiden | startup only | 876 | 372 | 504 |
| Samurai Maiden | whole game | 3,183 | 404 | 2,779 |
| Gravity Rush 2 | startup only | 767 | 368 | 399 |
| Gravity Rush 2 | whole game | 758 | 368 | 390 |

The startup row for Samurai Maiden has 26 imports from il2cpp, which the whole game provides.
Most of its increase is `PSNCore.prx`: 2,198 imports from `libSceNpCppWebApi`.

## 2. What the 9 modules need when they load

Read from their headers and decoded code. Nothing was run.

- `DT_INIT` (offset 0 in all 9) takes `(args, argp, function)`. It runs the preinit array and then
  the older constructor list. If the function is not 0 it jumps to it with `(args, argp)`, and
  otherwise to the module's own start routine, if it has one. **So the third argument must be 0.**
  shadPS4Plus gives it the address of `PT_SCE_PROCPARAM` (`core/module.cpp:96-100,201-202`,
  `core/linker.cpp:194-196`). None of the 9 has one: they have `PT_SCE_MODULE_PARAM`. rps5e gives
  it 0 (`ps5hle/src/modules.rs:340-383`).
- In all 9, the preinit, init and fini arrays are empty. AnyPS5 runs the init array after `DT_INIT`
  (`Module/src/DynamicLoader.cpp`); shadPS4Plus and rps5e do not. A late module with one is to
  stop by name.
- None exports `module_start` or `module_stop`, so nothing would be called twice.
- The four modules with no start routine (`PS4Util`, `cri_lips_unity`, `cri_ware_unity`,
  `lib_burst_generated`) would damage the stack if the slot `DT_INIT` tests were not 0. In each, it
  has no relocation and is 0.
- No export of a late module is also in our HLE or in another module of its title.
- `Il2CppUserAssemblies` has the only TLS: 0x150 bytes, all zero at the start. Its whole import
  list has `pthread_self`, `pthread_setspecific`, `__error` and `__tls_get_addr`, and its code
  calls them. Following direct calls, none of its 13 constructors, its start routine or its stop
  routine reaches any of the four. Constructors 7 and 11 create keys. Constructor 10 can reach
  `pthread_getspecific` only through `0x2fa350`, when its second argument is not 0, and
  constructor 10 passes 0 (`0x321239`). (It would read its key through `0x367a970`, which
  constructor 11 sets later.) Indirect calls were not followed. The two in constructors 6 and 7
  are jumps through tables, and the four in constructor 10 are behind the same argument.
- Of the others, only `UnityNpToolkit2` (`__error`) and `cri_ware_unity` (`scePthreadSelf`) import
  any of the names that were searched for, and each has one call. Their full import lists were
  searched; whether their constructors reach those calls was not traced this way.
- Late modules that use others: il2cpp uses `PS4Util` (2 functions) and `PSNCore` uses
  `PSNCommon` (36). `eboot.bin` uses 26 of il2cpp's symbols, 21 of them data.
- **Samurai Maiden's order, as its code is laid out:** main (`0xd04620`) loads `PS4Util`
  (`0xd0534b`), then il2cpp (`0xd05372` calls `0xd02bb0`, which loads it at `0xd02c41`), and then
  calls `0xcf4120` (`0xd05390`). If a load fails, it goes on. Both loads pass `flags`, `opt` and
  `pRes` as 0. Il2cpp's size is 0x34 or 0, and its `argp` comes from a global.
- **The 21 data slots** have addend 0, so each is to hold 0 until the load. 52 instructions in 27
  functions use them. 6 of those functions are reached from the entry by direct calls, each
  through `0xd05390` in the chain that was found. Other chains to them were not listed, and 21
  functions are not reached that way. None of the 326 constructors reaches a use by direct calls.
  **Calls through pointers were not followed, so an earlier use is not ruled out.** What the guest
  maps near address 0 has not been checked yet.

## 3. A guest function that halts (its own commit)

**Problem.** `FUNCTION` calls a title's function on a thread of its own, and answered with rax even
if that thread had halted. A caller took that value for the function's result, so a module whose
start halted would have been reported as loaded. The full-path test of late modules showed it.

**Change (the runner's C only).** A thread records whether it halted as soon as its function
returns, before the exit hook and the key destructors run. `FUNCTION` then answers `ERROR`. Every
call has its own thread, so each is judged by itself. The reason and the address still go to
stderr: putting them in the answer would change its form. `INVOKE` and `JOIN` did not change.

| How it stops | What happens |
|---|---|
| an instruction that cannot be lifted, such as `ud2` (class 4), memory outside the guest's (5), a target that is not lifted (6), and lost returns (8 and 9): tested | only its thread halts, and the answer is now `ERROR` |
| an unknown resume point (7; the flush test), and a return to a place that cannot be entered (10; not tested here) | the same |
| an import that fails, or a call made while the run ends (not tested here) | the import's own error is reported first; the answer is now `ERROR` |
| unmapped memory in the guest's range (tested), and the host's stack running out (not tested) | a host exception, which ends the process without an answer |

**Who uses `FUNCTION`:** Json2 (allocator and callbacks), AvPlayer (allocator, file reader and
events), Ngs2 (allocator handlers), Agc (command buffers), NetCtl and Np, including its toolkit and
older callbacks. Thread starts do not. Each passes the error on, so the run stops and the report
names the import that made the call. None turns it into a result. AvPlayer still frees its
buffer and closes its file, and Ngs2 gives its slot back. NetCtl and Np mark a callback as
told before they call it, and the run ends there. **Not changed:** NetCtl and `sceNpCheckCallback`
write `for x in untold(&mut lock(&table))`, and Rust keeps that lock until the loop ends. So,
from the code, they call the title with it held, although their comments say that they do not.

**`PROTOCOL` stays 1.** The rule: "Raise it when a message's form or meaning changes". No form
changed, and `relink_protocol.rs` passes. `ERROR` has always meant that a call has no result, and a
function that halted has none. A host at version 1 needs `CALL` and two values for a result, and
takes any other answer as an error. `parse_result` has not changed since version 1 (`0c7607a`).
An old package does as before with a new host, as no host code changed. A new package stops with an
old host, which does not misread the answer. **`CODE` stays 2:** nothing that makes the generated
code, `psxrs_cpu.h` or the dispatch table changed.

**Relink.** An old package keeps its behaviour until it is relinked, and needs no full build. The
relink test starts with a runner without the check. After the relink, `runner.c` has it, both
versions are the same, and the objects and generated code are not written again. Every title's
`runner.c` changes.

**What to look for in a title's log:** `lift thread halted`, with its thread, class, address and
registers, and then `lift guest stopped at lift protocol guest call: ERROR`. The `lift import
failed` line names the import. The title went on past these before. No title was run.

**Tests.** `runner_halt.rs` (opt-in, the real runner): five ways to halt, a good call after each,
nested calls both ways, two calls at once, a halt in the exit hook, and an access violation. Three
changes made on purpose each made tests fail: no check, the flag recorded after the hook, and one
flag for the whole run.

**`INVOKE` (its own commit):** only `scePthreadOnce` uses it. If its function halted, `INVOKE`
answered with rax, and the control was marked as done: the other threads went on as if the
function had run. Now it answers `ERROR`, so the control goes back to not done. The waiting
threads are woken, and the first caller's error stops the run by name. One of the woken threads
may call the function again before the run ends, and none waits for ever. `runner_halt.rs` tests
`INVOKE` like `FUNCTION`, and fails without the change. `os/tests/once_failed.rs` tests the once
control with three waiting threads. It passes without the change too: `startup_threads.rs` already
handled a failed call, and the runner did not report one. `PROTOCOL` and `CODE` stay as they are,
for the same reasons as for `FUNCTION`.

**NetCtl and NP callbacks (their own commit):** `sceNetCtlCheckCallback` (and its NP toolkit twin)
and `sceNpCheckCallback` took their table's lock in the `for` loop's own header, so the lock was
held until the loop ended, through every callback. A callback that registered or unregistered
waited on itself for ever. Each now takes the untold callbacks in a `let` first.
`os/tests/callback_reentry.rs` has a callback that unregisters itself and registers another; both
tests time out without the change. The other guest calls in `crates/os` were read for the same
pattern: none holds a lock while the title's code runs. `scePthreadCreate` holds the thread names
while the runner starts the thread, which only returns its id, and `_sceKernelSetThreadDtors` holds
its record while the runner stores the hook. Neither runs the title's code.

**Also found:** the host waits 30 s for an answer (`channel.rs`), so a longer call fails while its
thread goes on.

## 4. Build and link

- A late module is linked into the image like any other, at a fixed address after all of them. Its
  start is not among the initializers. The loader also starts from its `DT_FINI`, which nothing
  else names: none of the 9 real ones was lifted before (`roots::lifted`). No other module's is
  added. No startup module's `DT_FINI` is lifted in these two titles either, and the runner calls
  none.
- `ModuleManifest` has a new field, `late`, only for late modules. It says why a module cannot be
  loaded, if it cannot: a process parameter, an init, fini or preinit array that is not empty, or
  no `DT_INIT`. `ImportResolution` has a new value, `deferred`, for an import from another module's
  late exports. A program from before this cannot read a manifest with one.
- **Function slots** hold a host call that stops and names the module. A function that the HLE also
  has ends the run before the title starts. **Data slots** are not in the runner's list. Each
  symbol has its own 64 KiB in `0x7f4000000..0x7fc000000`, so a use before the load faults there,
  and the address says which symbol it was: they are in order of library and NID.
- **Nothing is mapped in `0x7f0000000..0x800000000`,** which is the gap between the runner's thread
  stacks and its map area, with 64 MiB to spare at each end. Only a title with late data needs
  this. The build refuses a symbol larger than its 64 KiB, an addend outside the symbol, and a
  module image in the range. The host refuses a title's mapping there, and a thread stack that
  could reach it. No call that only reserves memory is implemented. A test checks the stacks, TLS,
  data page and map area in the runner's constants. An index far outside an array can still leave.
- The build also refuses a weak import from a late module (rps5e gives it 0, and shadPS4Plus a
  stub), and a slot that is not eight aligned bytes. All 73 references in the two titles are
  strong.
- **TLS:** each late module has a block in every thread from the thread's start.

## 5. The calls

`crates/os/src/late_modules`; each file says which references it follows. Anything they do not
settle stops by name, with the path and `pRes` for a load. `sha1` 0.10.7 is new, for names' NIDs.

| Call | What it does |
|---|---|
| `sceKernelLoadStartModule` | First binds every slot that imports from the module, then lets the queries report it, and then calls `DT_INIT(args, argp, 0)`. What that returns goes to `pRes`, and a negative value does not undo the load. Another load adds a reference. A missing file is ENOENT |
| `sceKernelStopUnloadModule` | For the last reference: calls `DT_FINI(args, argp, 0)`, hides the module and puts back what its slots held. Before that it only drops one. An unknown handle, or one of a module that is not loaded, is ESRCH |
| `sceKernelDlsym` | Finds a name's NID among the module's exports. Handle 0 is the main program. Anything not found is ESRCH |

- **These stop by name:** flags, options, null arguments, stopping handle 0, a `pRes` for a missing
  file, for another load or for a stop that only drops a reference, a relative path, a path
  outside the title's mounts (system modules too), a file that is not a module or is not in the
  build, the main program, unloading the last reference of a startup module, loading a module
  again after it was unloaded, and stopping a module while it starts or stops. So do a
  symbol that has two addresses, a name that is itself a NID, and, for handle 0, a symbol that
  only other modules have.
- **No lock is held while the title's code runs.** If a module is starting, a load from main or a
  thread made with `scePthreadCreate` waits for it. A load from any other thread stops by name,
  as it could be the thread that runs the start: `FUNCTION` does not say which thread it made. So
  two starts that load each other stop too. A thread made with libSceUlt counts as "other", and
  so can one that loads before its `scePthreadCreate` call has recorded it. If a title's thread
  waits for a module whose start waits for that thread, both wait for ever. The console would
  probably hang there too, so this is not looked for.
- **Slot writes:** each is one aligned write of eight bytes, made before any of the module's code
  runs. Another thread can find some slots bound and others not. `NtWriteVirtualMemory` is not
  documented to be atomic. Before a load, function slots hold the stop and data slots hold an
  address that faults, so **a torn write could only be seen during the load itself.** That is not
  ruled out.

**What a title can tell from the console:**

- `DT_INIT` and `DT_FINI` run on a new thread, with its own id, TLS and `errno`, and a stack of
  1 MiB. They can wait for ever for a lock that the caller holds. The host's limit of 30 s for an
  answer also applies to them: a longer start fails by name while its thread goes on. Il2cpp's 13
  constructors have not been timed, so it is not known whether they come near it.
- Before the load, a late module's memory is mapped and can be read, and its TLS blocks exist. Its
  address is the same in every run. After it is unloaded, its memory stays mapped, and its code
  can be called through a kept pointer. Handles are places in the build's list.

**Tests.** `relinker/tests/late_modules.rs`, `os/tests/late_modules`, and the host's
`lift_run/tests/late_modules.rs` and `closed.rs`. `lift/tests/late_run` is opt-in: it takes two
real ELF modules, which clang and lld make, through discovery, the real build, the real runner and
the real host. Its cases: the whole life of a module, with TLS in a thread that started before the
load, the queries, an exception caught across its functions, and the unload; a call before the
load, after a load that failed, and after the unload; a use of its data before the load, whose
fault is at that symbol's address; and a start that halts. The old code has none of these calls.
Four changes made on purpose made tests fail: a second load that starts the module again, slots
that are not bound, a halted start that counts as a return, and a `DT_FINI` that is not lifted.

## 6. Size

**Size:** the lift plan gives Samurai Maiden (with its update) 15,169,472 strong instructions.
9,286,985 are in late modules (il2cpp has 8,871,404), and 5,882,487 in the others. The same plan
gives Neptunia 2,712,337, as its build recorded (REBUILD.md). At that build's rate, compiling
would take about 46 minutes at 8 jobs. That is a rough size: nothing was generated or compiled,
and memory use and the link are not known.
