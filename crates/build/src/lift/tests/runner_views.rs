//! Opt-in (`PSXRS_LIFT_PROBE`: it compiles the generated runner with llvm-mingw's clang): guest
//! memory as shared sections (docs/12 F3). The runner keeps every commit as a logged section and
//! this test mirrors them (`GuestView`), as the host does: what one side writes the other reads;
//! a commit over committed memory keeps its bytes; an `UNMAP` in the middle of a view keeps both
//! sides of it; memory mapped again after an `UNMAP` reads zero; an unmapped range is refused.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;

use crate::constants::track as words;
use crate::services::platform::{GuestView, TrackBlock};

const FIRST: u64 = 0x8_0000_0000;

fn guest(poll: bool) -> String {
    let unwind = translator::emit_unwind(&[]);
    // Report the old value on a different watch page before polling the shared word.
    let action = if poll {
        format!(
            "uint32_t*p=(uint32_t*)(uintptr_t)(LX_MEMORY_BASE(c)+{FIRST:#x}ull);\
             lx_store(c,{FIRST:#x}ull+4096,4,__atomic_load_n(p,__ATOMIC_ACQUIRE));\
             while(__atomic_load_n(p,__ATOMIC_ACQUIRE)!=99){{}}"
        )
    } else {
        format!("lx_store(c,{FIRST:#x}ull+8,8,7);")
    };
    format!(
        "#include \"psxrs_cpu.h\"\nvoid lx_host_import(Cpu*c,uint32_t x);\n\
         void lx_dispatch(Cpu*c){{uint64_t top=c->gpr[4];c->gpr[4]=top-0x100;\
         lx_store(c,c->gpr[4],8,0x400010ull);lx_host_import(c,0);\
         {action}\
         c->gpr[4]=top-0x100;lx_store(c,c->gpr[4],8,0x400020ull);lx_host_import(c,0);\
         c->gpr[4]=top;lx_import_return(c);}}\n{unwind}"
    )
}

struct Peer {
    child: Child,
    output: Option<BufReader<std::process::ChildStdout>>,
}

impl Drop for Peer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Peer {
    fn line(&mut self) -> String {
        let mut line = String::new();
        self.output
            .as_mut()
            .unwrap()
            .read_line(&mut line)
            .expect("line");
        line.trim_end().to_owned()
    }

    fn say(&mut self, line: &str) {
        let input = self.child.stdin.as_mut().expect("stdin");
        writeln!(input, "{line}").expect("write");
        input.flush().expect("flush");
    }

    fn ask(&mut self, command: &str) -> String {
        self.say(&format!("REQ 77 1 {command}"));
        self.line()
    }

    fn map(&mut self, address: u64, size: u64) {
        let mapped = self.ask(&format!("MAP {address:x} {size:x} 3 4000"));
        assert_eq!(mapped, format!("RES 77 MAPPED {address:x}"));
    }

    /// Returns from the import the guest waits in; the next call line.
    fn resume(&mut self, call: &str) -> String {
        let request = call.split(' ').nth(1).expect("request").to_owned();
        self.say(&format!("RES {request} RETURN I 0"));
        self.line()
    }
}

fn start(root: &std::path::Path, block: &TrackBlock, poll: bool) -> Peer {
    let clang = crate::lift::toolchain::clang().expect("clang");
    let import = serde_json::json!({
        "requester": "eboot.bin", "slot": 0x1000, "nid": "NID", "library": "libkernel",
        "resolution": "missing", "provider": null, "symbol_kind": 2, "relocation_kind": 7,
        "addend": 0
    });
    let mut manifest = super::super::manifest(&[]);
    manifest.imports = vec![serde_json::from_value(import).expect("import")];
    let runner = super::super::source(&manifest, 0x40_0000)
        .expect("source")
        .replace(
            "if(load_modules())return 3;",
            "if(!commit_guest(0x1000,0x1000,PAGE_READWRITE))return 3;",
        );
    std::fs::write(root.join("runner.c"), runner).expect("runner");
    std::fs::write(root.join("guest.c"), guest(poll)).expect("guest");
    std::fs::write(root.join("psxrs_cpu.h"), translator::runtime_header()).expect("header");
    let image = crate::lift::toolchain::link(&clang, root, &[root.join("guest.c")]).expect("link");
    let mut child = Command::new(image)
        .current_dir(root)
        .env("PSXRS_X5_CONTINUE", "1")
        .env(words::ENV, block.name())
        .env(words::VIEWS_ENV, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("runner");
    let output = BufReader::new(child.stdout.take().expect("stdout"));
    Peer {
        child,
        output: Some(output),
    }
}

#[test]
fn checked_release_through_a_real_lift_mirror() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let root = std::env::temp_dir().join(format!("psxrs-release-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let name = format!("Local\\psxrs-release-test-{}", std::process::id());
    let block = TrackBlock::create(&name).unwrap();
    let mut peer = start(&root, &block, true);
    eprintln!("CPU lift probe PID {}", peer.child.id());
    let call = peer.line();
    assert!(call.contains(" CALL 0 400010 "));
    let request = u64::from_str_radix(call.split_whitespace().nth(1).unwrap(), 16).unwrap();
    let output = peer.output.take().unwrap();
    crate::cli::lift_run::lift_protocol::release_runner::check(
        &mut peer.child,
        output,
        block,
        FIRST,
        request,
    );
    drop(peer);
    std::fs::remove_dir_all(root).unwrap();
}

fn read(view: &GuestView, address: u64, length: usize) -> Vec<u8> {
    let mut bytes = vec![0xee; length];
    view.read(address, &mut bytes).expect("mirrored");
    bytes
}

#[test]
fn the_host_and_the_runner_share_guest_memory_through_logged_sections() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let root = std::env::temp_dir().join(format!("psxrs-runner-views-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("folder");
    let name = format!("Local\\psxrs-views-test-{}", std::process::id());
    let mut block = TrackBlock::create(&name).expect("block");
    let mut peer = start(&root, &block, false);
    block.attach(&peer.child).expect("attach");
    let block = Arc::new(block);
    let view = GuestView::open(Arc::clone(&block), &peer.child).expect("mirror");
    let call = peer.line();
    assert!(call.contains(" CALL 0 400010 "), "{call}");
    assert!(view.active(), "the runner keeps guest memory as sections");
    peer.map(FIRST, 0xc000);
    assert_eq!(
        read(&view, FIRST, 16),
        vec![0; 16],
        "a new mapping reads zero"
    );
    view.write(FIRST + 0x10, b"hello").expect("host write");
    let seen = peer.ask(&format!("READ {:x} 5", FIRST + 0x10));
    assert_eq!(
        seen, "RES 77 68656c6c6f",
        "the runner reads the host's write"
    );
    let call = peer.resume(&call);
    assert!(call.contains(" CALL 0 400020 "), "{call}");
    assert_eq!(
        read(&view, FIRST + 8, 1),
        [7],
        "the host reads the guest's write"
    );
    // Over the last 16 KiB of the first mapping and 16 KiB past it.
    peer.map(FIRST + 0x8000, 0x8000);
    assert_eq!(
        read(&view, FIRST + 0x10, 5),
        b"hello",
        "committing again keeps the bytes"
    );
    assert_eq!(read(&view, FIRST + 0xc000, 4), [0; 4]);
    assert_eq!(
        peer.ask(&format!("UNMAP {:x} 4000", FIRST + 0x4000)),
        "RES 77 OK"
    );
    assert_eq!(
        read(&view, FIRST + 0x10, 5),
        b"hello",
        "the part before stays"
    );
    assert_eq!(
        read(&view, FIRST + 0x8000, 4),
        [0; 4],
        "the part after stays"
    );
    let mut byte = [0];
    assert!(
        view.read(FIRST + 0x4000, &mut byte).is_err(),
        "the hole is refused"
    );
    let hole = peer.ask(&format!("QUERY {:x} 4000", FIRST + 0x4000));
    assert_eq!(hole, "RES 77 MAPPED 0");
    view.write(FIRST + 0x4ff0, &[1])
        .expect_err("nothing to write into");
    peer.map(FIRST + 0x4000, 0x4000);
    assert_eq!(
        read(&view, FIRST + 0x4000, 8),
        [0; 8],
        "mapped again, it reads zero"
    );
    assert!(block.log_count() >= 4, "every view is logged");
    let done = peer.resume(&call);
    assert!(done.starts_with("DONE "), "{done}");
    drop(peer);
    std::fs::remove_dir_all(root).expect("remove");
}
