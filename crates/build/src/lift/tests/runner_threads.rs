//! A guest thread's `Cpu` has the alignment its type promises the compiler: Tetris Forever's
//! second thread faulted on an aligned 32-byte move when it did not. The default run checks the
//! text. `PSXRS_LIFT_PROBE` compiles the real runner with llvm-mingw's clang and runs it. Its
//! `calloc` is replaced by one that gives what `calloc` promises and no more, so a `Cpu` that
//! comes from there is misaligned every time.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

#[path = "runner_flush.rs"]
mod flush;
#[path = "runner_halt.rs"]
mod halt;
#[cfg(windows)]
#[path = "runner_hooks.rs"]
mod hooks;
#[cfg(windows)]
#[path = "runner_poll.rs"]
mod poll;
#[path = "runner_precision.rs"]
mod precision;
#[path = "runner_self.rs"]
mod self_calls;
#[cfg(windows)]
#[path = "runner_slots.rs"]
mod slots;
#[path = "runner_start.rs"]
mod start;

const THREADS: usize = 32;
const ALIGNMENT: u64 = 32;
const LIMIT: Duration = Duration::from_secs(30);

/// Main waits in its import. Each thread moves its whole `ymm` with aligned 32-byte moves, and
/// answers with the address of its `Cpu`. Both return as guest code does: the runner checks it.
const GUEST: &str = r#"#include "psxrs_cpu.h"
void lx_dispatch(Cpu*c){
  if(c->rip==0x400000ull){uint64_t top=c->gpr[4];c->gpr[4]-=0x100;lx_store(c,c->gpr[4],8,0x400010ull);
    lx_host_import(c,0);c->gpr[4]=top;lx_import_return(c);return;}
  for(int i=0;i<16;i++)__asm__ volatile("vmovdqa (%0),%%ymm0\n\tvmovdqa %%ymm0,(%0)\n\tvzeroupper"
    ::"r"(&c->ymm[i]):"xmm0","memory");
  c->gpr[0]=(uint64_t)(uintptr_t)c;lx_import_return(c);}
"#;

/// Blocks at 16 past a multiple of 32. They are never given back, so `free` does nothing.
const SIXTEEN: &str = r#"
static __attribute__((noinline)) void*sixteen(size_t size){
  unsigned char*p=malloc(size+64);if(!p)return 0;memset(p,0,size+64);
  return (void*)((((uintptr_t)p+31)&~(uintptr_t)31)+16);}
#define calloc(n,size) sixteen((n)*(size))
#define free(p) ((void)(p))
"#;

struct Runner {
    root: PathBuf,
    child: Child,
    lines: Receiver<String>,
}

/// A failed check must not leave the runner behind.
impl Drop for Runner {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Runner {
    /// The real runner, after `change`, with `GUEST` in place of the dispatch table.
    fn start(name: &str, change: impl Fn(String) -> String) -> Self {
        let source = super::source(&super::manifest(&[]), 0x40_0000).expect("source");
        Self::start_source(name, &change(source), GUEST, &[])
    }

    /// A runner and a guest in place of the dispatch table, in a run that continues into the
    /// game. `variables` are set too, and one that is empty is not set at all.
    fn start_source(name: &str, source: &str, guest: &str, variables: &[(&str, &str)]) -> Self {
        let clang = crate::lift::toolchain::clang().expect("clang");
        let root = std::env::temp_dir().join(format!("psxrs-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("folder");
        let write = |name: &str, text: &str| std::fs::write(root.join(name), text).expect("file");
        write("runner.c", source);
        write(
            "guest.c",
            &format!("{guest}{}", translator::emit_unwind(&[])),
        );
        write("psxrs_cpu.h", &translator::runtime_header());
        let objects = [root.join("guest.c")];
        let image = crate::lift::toolchain::link(&clang, &root, &objects).expect("link");
        let mut command = Command::new(image);
        command.current_dir(&root).env("PSXRS_X5_CONTINUE", "1");
        for (name, value) in variables {
            match value.is_empty() {
                true => command.env_remove(name),
                false => command.env(name, value),
            };
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(std::fs::File::create(errors(&root)).expect("errors"))
            .spawn()
            .expect("runner");
        let output = BufReader::new(child.stdout.take().expect("stdout"));
        let (send, lines) = channel();
        std::thread::spawn(move || {
            for line in output.lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        Self { root, child, lines }
    }

    fn errors(&self) -> String {
        std::fs::read_to_string(errors(&self.root)).unwrap_or_default()
    }

    fn line(&self) -> String {
        let line = self.lines.recv_timeout(LIMIT);
        line.unwrap_or_else(|error| panic!("{error}; the runner said {:?}", self.errors()))
    }

    fn say(&mut self, line: &str) {
        let input = self.child.stdin.as_mut().expect("stdin");
        writeln!(input, "{line}").expect("write");
        input.flush().expect("flush");
    }

    fn exit_code(&mut self) -> Option<i32> {
        let started = Instant::now();
        while started.elapsed() < LIMIT {
            if let Some(status) = self.child.try_wait().expect("status") {
                return status.code();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        None
    }
}

fn errors(root: &Path) -> PathBuf {
    root.join("stderr.txt")
}

/// The request's id, which its answer names.
fn request(line: &str) -> String {
    line.split(' ').nth(1).expect("request").to_owned()
}

fn sixteen(source: String) -> String {
    let first = "#define LX_SENTINEL";
    let changed = source.replacen(first, &format!("{SIXTEEN}{first}"), 1);
    assert_ne!(changed, source);
    changed
}

#[test]
fn a_thread_gives_its_cpu_back_to_the_aligned_heap_on_every_path() {
    let source = super::source(&super::manifest(&[]), 0x40_0000).expect("source");
    assert_eq!(source.matches("_aligned_malloc(").count(), 1);
    assert_eq!(source.matches("_aligned_free(c);").count(), 3);
    let start = source.find("guest_start(void*value){").expect("start");
    let body = &source[start..start + source[start..].find("/* `more`").expect("end")];
    // Every return but the one for no block gives the block back first.
    assert_eq!(body.matches("return ").count(), 4);
    assert_eq!(body.matches("_aligned_free(c);return ").count(), 3);
    assert!(!source.contains("calloc(") && !source.contains("{free(c)"));
}

#[test]
fn every_threads_cpu_takes_aligned_moves() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let mut runner = Runner::start("runner-threads", sixteen);
    let main = runner.line();
    assert!(main.contains(" CALL 0 400010 "), "{main}");
    for _ in 0..THREADS {
        runner.say("REQ 77 1 SPAWN 500000 0 10000 0 0");
    }
    // A finishing thread asks for its destructors and keeps its `Cpu` until it has the answer,
    // so all of them are alive together.
    let (mut threads, mut waiting) = (Vec::new(), Vec::new());
    while threads.len() < THREADS || waiting.len() < THREADS {
        let line = runner.line();
        match line.strip_prefix("RES 77 CALL ") {
            Some(answer) => threads.push(answer.split(' ').next().expect("id").to_owned()),
            None => {
                assert!(line.contains(" CALL 4294967295 0 "), "{line}");
                waiting.push(request(&line));
            }
        }
    }
    for id in &waiting {
        runner.say(&format!("RES {id} RETURN I 0"));
    }
    let mut addresses = std::collections::BTreeSet::new();
    for id in &threads {
        runner.say(&format!("REQ 78 1 JOIN {id}"));
        let line = runner.line();
        let joined = line.strip_prefix(&format!("RES 78 CALL {id} "));
        let address = u64::from_str_radix(joined.unwrap_or_else(|| panic!("{line}")), 16);
        addresses.insert(address.expect("address"));
    }
    println!("{THREADS} threads, {addresses:x?}");
    assert_eq!(addresses.len(), THREADS);
    assert!(addresses.iter().all(|address| address % ALIGNMENT == 0));
    runner.say(&format!("RES {} RETURN I 0", request(&main)));
    assert!(runner.line().starts_with("DONE 0 "));
    assert_eq!(runner.exit_code(), Some(0), "{}", runner.errors());
}

/// A misaligned block ends the run before anything uses it, and says so.
#[test]
fn a_misaligned_cpu_stops_the_run_by_name() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let mut runner = Runner::start("runner-misaligned", |source| {
        let allocation = "_aligned_malloc(sizeof(Cpu),_Alignof(Cpu))";
        assert!(source.contains(allocation));
        sixteen(source).replace(allocation, "sixteen(sizeof(Cpu))")
    });
    runner.line();
    runner.say("REQ 77 1 SPAWN 500000 0 10000 0 0");
    assert_eq!(runner.exit_code(), Some(9), "{}", runner.errors());
    let text = runner.errors();
    assert!(
        text.contains("lift thread misaligned thread=2 cpu="),
        "{text}"
    );
    assert!(
        text.contains(" alignment=32") && !text.contains("host exception"),
        "{text}"
    );
}
