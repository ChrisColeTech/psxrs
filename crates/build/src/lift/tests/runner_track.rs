//! Push-model write tracking in the real runner (docs/12 F2). The layout check always runs; the
//! runner check is opt-in (`PSXRS_LIFT_PROBE`: it compiles the generated runner with llvm-mingw's
//! clang). Its guest stops at an import; the test maps two pages, arms the first as a look would,
//! makes the second read-only, and writes the first itself with it disarmed. The guest then
//! writes the first page (an armed page: the runner's handler disarms it and the write lands),
//! stops at a second import, and writes the second page, which still faults as a host exception.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};

use crate::constants::track as words;
use crate::services::platform::{ProcessMemory, TrackBlock};

#[path = "runner_views.rs"]
mod views;

const FIRST: u64 = 0x8_0000_0000;
const SECOND: u64 = FIRST + 0x8000;

#[test]
fn the_runner_and_the_host_agree_on_the_tracking_layout() {
    let source = super::source(&super::manifest(&[]), 0x40_0000).expect("source");
    for (name, value) in [
        ("READY", words::READY),
        ("LOCKS", words::LOCKS as u64),
        ("STRIPE", words::STRIPE_PAGES),
        ("ARMED", words::ARMED as u64),
        ("PLAIN", words::PLAIN as u64),
        ("CLEAN", words::CLEAN as u64),
        ("BYTES", words::BLOCK_BYTES as u64),
    ] {
        let line = format!("#define LX_TRACK_{name} {value:#x}ull\n");
        assert!(source.contains(&line), "{line}");
    }
    for (name, value) in [
        ("MAPPED", words::MAPPED),
        ("LOG", words::LOG),
        ("ENTRIES", words::LOG_ENTRIES),
    ] {
        let line = format!("#define LX_VIEW_{name} {value:#x}ull\n");
        assert!(source.contains(&line), "{line}");
    }
    for (name, value) in [
        ("COUNT", words::LOG_COUNT),
        ("GENERATION", words::LOG_GENERATION),
        ("SEEN", words::LOG_SEEN),
    ] {
        assert!(
            source.contains(&format!("#define LX_VIEW_{name} {value}\n")),
            "{name}"
        );
    }
    assert_eq!(words::LOG_ENTRY_BYTES, 6 * 8, "LxView is six u64 words");
    assert!(source.contains(&format!("getenv(\"{}\")", words::ENV)));
    assert_eq!(words::FAULTS, 8, "the handler counts at lx_track+8");
}

fn guest() -> String {
    let unwind = translator::emit_unwind(&[]);
    format!(
        "#include \"psxrs_cpu.h\"\nvoid lx_host_import(Cpu*c,uint32_t x);\n\
         void lx_dispatch(Cpu*c){{uint64_t top=c->gpr[4];c->gpr[4]=top-0x100;\
         lx_store(c,c->gpr[4],8,0x400010ull);lx_host_import(c,0);\
         lx_store(c,{FIRST:#x}ull+8,8,7);\
         c->gpr[4]=top-0x100;lx_store(c,c->gpr[4],8,0x400020ull);lx_host_import(c,0);\
         lx_store(c,{SECOND:#x}ull,8,1);c->gpr[4]=top;lx_import_return(c);}}\n{unwind}"
    )
}

struct Peer {
    child: Child,
    output: BufReader<std::process::ChildStdout>,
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
        self.output.read_line(&mut line).expect("line");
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
}

/// What a look does to a page it reports: read-only, then armed, under the stripe lock.
fn arm(block: &TrackBlock, base: u64, page: u64) {
    assert!(block.lock(page / words::STRIPE_PAGES));
    assert!(block.protect(base, page, 1, false));
    block.set_page_bit(words::ARMED, page, true);
    block.unlock(page / words::STRIPE_PAGES);
}

fn armed(block: &TrackBlock, page: u64) -> bool {
    block.page_bit(words::ARMED, page)
}

fn plain(block: &TrackBlock, page: u64) -> bool {
    block.page_bit(words::PLAIN, page)
}

fn start(root: &std::path::Path, block: &TrackBlock) -> Peer {
    let clang = crate::lift::toolchain::clang().expect("clang");
    let import = serde_json::json!({
        "requester": "eboot.bin", "slot": 0x1000, "nid": "NID", "library": "libkernel",
        "resolution": "missing", "provider": null, "symbol_kind": 2, "relocation_kind": 7,
        "addend": 0
    });
    let mut manifest = super::manifest(&[]);
    manifest.imports = vec![serde_json::from_value(import).expect("import")];
    let runner = super::source(&manifest, 0x40_0000)
        .expect("source")
        .replace(
            "if(load_modules())return 3;",
            "if(!commit_guest(0x1000,0x1000,PAGE_READWRITE))return 3;",
        );
    std::fs::write(root.join("runner.c"), runner).expect("runner");
    std::fs::write(root.join("guest.c"), guest()).expect("guest");
    std::fs::write(root.join("psxrs_cpu.h"), translator::runtime_header()).expect("header");
    let image = crate::lift::toolchain::link(&clang, root, &[root.join("guest.c")]).expect("link");
    let mut child = Command::new(image)
        .current_dir(root)
        .env("PSXRS_X5_CONTINUE", "1")
        .env(words::ENV, block.name())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("runner");
    let output = BufReader::new(child.stdout.take().expect("stdout"));
    Peer { child, output }
}

#[test]
fn an_armed_page_is_disarmed_by_the_guest_write_and_a_read_only_page_still_faults() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let root = std::env::temp_dir().join(format!("psxrs-runner-track-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("folder");
    let name = format!("Local\\psxrs-track-test-{}", std::process::id());
    let mut block = TrackBlock::create(&name).expect("block");
    let mut peer = start(&root, &block);
    block.attach(&peer.child).expect("attach");
    let memory = ProcessMemory::open(&peer.child).expect("memory");
    let call = peer.line();
    assert!(call.contains(" CALL 0 400010 "), "{call}");
    assert!(
        block.ready(),
        "the runner maps the block before its first call"
    );
    let request = call.split(' ').nth(1).expect("request").to_owned();
    let (first, second) = (FIRST / 0x1000, SECOND / 0x1000);
    for page in [FIRST, SECOND] {
        assert_eq!(
            peer.ask(&format!("MAP {page:x} 4000 3 4000")),
            format!("RES 77 MAPPED {page:x}")
        );
    }
    assert!(plain(&block, first) && plain(&block, second) && !armed(&block, first));
    let base = peer.ask("BASE");
    let base =
        u64::from_str_radix(base.strip_prefix("RES 77 BASE ").expect("base"), 16).expect("hex");
    assert_eq!(peer.ask(&format!("PROTECT {SECOND:x} 4000 1")), "RES 77 OK");
    assert!(!plain(&block, second), "a read-only page is not plain");
    // A host write into an armed page: disarmed first (the kernel can't write it), then written.
    arm(&block, base, first);
    assert!(
        memory.write(base + FIRST, &[5]).is_err(),
        "an armed page refuses the kernel"
    );
    assert!(block.lock(first / words::STRIPE_PAGES));
    assert!(block.protect(base, first, 1, true));
    block.set_page_bit(words::ARMED, first, false);
    memory.write(base + FIRST, &[5]).expect("host write");
    block.unlock(first / words::STRIPE_PAGES);
    arm(&block, base, first);
    // The stripe summary (FLWIN C4): marked clean as a look would, cleared by the guest's fault.
    let stripe = first / words::STRIPE_PAGES;
    block.set_page_bit(words::CLEAN, stripe, true);
    peer.say(&format!("RES {request} RETURN I 0"));
    let call = peer.line();
    assert!(call.contains(" CALL 0 400020 "), "{call}");
    assert_eq!(block.faults(), 1, "the guest's write faulted once");
    assert!(!armed(&block, first), "and disarmed its page");
    assert!(
        !block.page_bit(words::CLEAN, stripe),
        "the fault cleared the stripe's summary"
    );
    let mut bytes = [0u8; 16];
    memory.read(base + FIRST, &mut bytes).expect("read");
    assert_eq!((bytes[0], bytes[8]), (5, 7), "both writes landed");
    let request = call.split(' ').nth(1).expect("request").to_owned();
    peer.say(&format!("RES {request} RETURN I 0"));
    let mut text = String::new();
    let mut errors = peer.child.stderr.take().expect("stderr");
    errors.read_to_string(&mut text).expect("stderr text");
    let status = peer.child.wait().expect("exit");
    assert_eq!(
        status.code().map(|code| code as u32),
        Some(0xc000_0005),
        "{text}"
    );
    assert!(text.contains(&format!(" guest={SECOND:x} ")), "{text}");
    drop(peer);
    std::fs::remove_dir_all(root).expect("remove");
}
