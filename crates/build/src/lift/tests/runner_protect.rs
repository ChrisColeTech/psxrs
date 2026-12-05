//! Opt-in (`PSXRS_LIFT_PROBE`: it compiles the generated runner with llvm-mingw's clang): the
//! real runner changes real pages. Its guest maps a page either side of a hole, asks for the
//! range to be protected through an import, reads both pages and then writes the second.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};

/// In the map area: two pages of 16 KiB that the test maps, with one between them that it does
/// not.
const FIRST: u64 = 0x8_0000_0000;
const SECOND: u64 = FIRST + 0x8000;
const HOST_IMPORT: u64 = 0x7fff_0000_0000_0000;

/// The guest's only function, in place of the dispatch table: the import, the two reads (kept
/// in rbx), the write, and its return.
fn guest() -> String {
    let unwind = translator::emit_unwind(&[]);
    format!(
        "#include \"psxrs_cpu.h\"\nvoid lx_host_import(Cpu*c,uint32_t x);\n\
         void lx_dispatch(Cpu*c){{uint64_t top=c->gpr[4];c->gpr[4]-=0x100;\
         lx_store(c,c->gpr[4],8,0x400010ull);lx_host_import(c,0);\
         c->gpr[3]=lx_load(c,{FIRST:#x}ull,8)+lx_load(c,{SECOND:#x}ull,8);\
         if(!c->gpr[3])lx_store(c,{SECOND:#x}ull,8,1);\
         c->gpr[4]=top;lx_import_return(c);}}\n{unwind}"
    )
}

struct Peer {
    child: Child,
    output: BufReader<std::process::ChildStdout>,
}

/// A failed check must not leave the runner behind: it waits for its import's answer.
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

#[test]
fn the_runner_protects_committed_pages_and_a_guest_write_names_its_address() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let clang = crate::lift::toolchain::clang().expect("clang");
    let root = std::env::temp_dir().join(format!("psxrs-runner-protect-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("folder");
    let import = serde_json::json!({
        "requester": "eboot.bin", "slot": 0x1000, "nid": "NID", "library": "libkernel",
        "resolution": "missing", "provider": null, "symbol_kind": 2, "relocation_kind": 7,
        "addend": 0
    });
    let mut manifest = super::manifest(&[]);
    manifest.imports = vec![serde_json::from_value(import).expect("import")];
    let runner = super::source(&manifest, 0x40_0000).expect("source");
    assert!(runner.contains(&format!("{HOST_IMPORT:#x}ull")));
    // the import's slot is in no module here
    let runner = runner.replace(
        "if(load_modules())return 3;",
        "if(!commit_guest(0x1000,0x1000,PAGE_READWRITE))return 3;",
    );
    std::fs::write(root.join("runner.c"), runner).expect("runner");
    std::fs::write(root.join("guest.c"), guest()).expect("guest");
    std::fs::write(root.join("psxrs_cpu.h"), translator::runtime_header()).expect("header");
    let image = crate::lift::toolchain::link(&clang, &root, &[root.join("guest.c")]).expect("link");
    let mut child = Command::new(image)
        .current_dir(&root)
        .env("PSXRS_X5_CONTINUE", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("runner");
    let output = BufReader::new(child.stdout.take().expect("stdout"));
    let mut peer = Peer { child, output };
    let call = peer.line();
    assert!(call.contains(" CALL 0 400010 "), "{call}");
    let request = call.split(' ').nth(1).expect("request").to_owned();
    for page in [FIRST, SECOND] {
        let mapped = peer.ask(&format!("MAP {page:x} 4000 3 4000"));
        assert_eq!(mapped, format!("RES 77 MAPPED {page:x}"));
    }
    // both pages, the hole between them and the uncommitted memory after them
    let protected = peer.ask(&format!("PROTECT {FIRST:x} 10000 1"));
    assert_eq!(protected, "RES 77 OK");
    assert_eq!(
        peer.ask(&format!("QUERY {SECOND:x} 4000")),
        "RES 77 MAPPED 1"
    );
    let hole = peer.ask(&format!("QUERY {:x} 4000", FIRST + 0x4000));
    assert_eq!(hole, "RES 77 MAPPED 0", "protecting maps nothing");
    // a checked reservation is refused over a committed page, placed over the hole, and
    // commits nothing
    let over = peer.ask(&format!("RESERVE {FIRST:x} 4000 4000 1"));
    assert_eq!(over, "RES 77 MAPPED 0");
    let placed = peer.ask(&format!("RESERVE {:x} 4000 4000 1", FIRST + 0x4000));
    assert_eq!(placed, format!("RES 77 MAPPED {:x}", FIRST + 0x4000));
    let still = peer.ask(&format!("QUERY {:x} 4000", FIRST + 0x4000));
    assert_eq!(still, "RES 77 MAPPED 0", "reserving commits nothing");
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
    let named = format!(" guest={SECOND:x} thread=1 ");
    assert!(text.contains("lift host exception code=c0000005"), "{text}");
    assert!(
        text.contains(" access=1 ") && text.contains(&named),
        "{text}"
    );
    std::fs::remove_dir_all(root).expect("remove");
}
