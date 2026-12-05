//! A small real build for the relink tests: generated code in two chunks, compiled, linked and
//! recorded as `build` does, in `<root>\Game_data` with `Game.exe` beside it. Its runner can be an
//! older one, which prints `OLD` where the current one prints `DONE`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

use crate::lift::relink::{LinkRecord, Relinked, Request, run};
use crate::lift::toolchain::{self, parts::Part, split_link};
use crate::lift::{Manifest, cache, hash, publish, runner};

const ENTRY: u64 = 0x40_0000;
const SECOND: u64 = 0x40_1000;
/// What makes `FUNCTION` and `INVOKE` answer `ERROR` for a function that halts. The older runner
/// has neither.
pub const HALTED: &str = "&&!halted";

pub struct Package {
    pub root: PathBuf,
    pub data: PathBuf,
    pub player: PathBuf,
    pub host: PathBuf,
}

impl Drop for Package {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// Every file under a folder: its hash, and when it was written.
pub type Files = BTreeMap<PathBuf, (String, SystemTime)>;

pub fn files(root: &Path) -> Files {
    let mut found = Files::new();
    for entry in std::fs::read_dir(root).expect("list") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            let written = path.metadata().expect("metadata").modified().expect("time");
            found.insert(path.clone(), (hash::file(&path).expect("hash"), written));
        }
    }
    found
}

pub fn native() -> relinker::NativeManifest {
    let json = serde_json::json!({
        "schema": 2, "backend": "lift", "console": "", "title": "", "title_id": "",
        "image_sha256": "", "exports": [], "patches": [], "fallbacks": [],
        "modules": [{
            "path": "eboot.bin", "main": true, "original_base": 0, "selected_base": 0x1000,
            "entry": 0, "tls_slot": null, "tls": null, "initializer": null, "finalizer": null,
            "output": "module", "sha256": "", "segments": []
        }],
        "imports": [{
            "requester": "eboot.bin", "slot": 0x1000, "nid": "NID", "library": "libkernel",
            "resolution": "missing", "provider": null, "symbol_kind": 2, "relocation_kind": 1,
            "addend": -16
        }],
        "runtime": {
            "initializers": [], "finalizers": [], "tls_callbacks": [], "main": ENTRY,
            "thread_entry": null, "callback": null, "red_zone_leaf": null,
            "process_parameters": null, "main_stack_size": 0x10_0000, "boundary": null
        }
    });
    serde_json::from_value(json).expect("native manifest")
}

/// Builds it: in two parts when `split`, with the older runner when `old`, and with `relink`'s
/// record when `recorded`.
pub fn build(name: &str, split: bool, old: bool, recorded: bool) -> Package {
    let root = std::env::temp_dir().join(format!("psxrs-relink-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let data = root.join("Game_data");
    std::fs::create_dir_all(data.join("generated")).expect("folders");
    let write = |name: &str, bytes: &[u8]| std::fs::write(data.join(name), bytes).expect("write");
    // the files a build writes (`generate.rs`): the package header, its declarations, the runtime
    let declared = crate::lift::generate::package_header().expect("header");
    let index = translator::HeaderIndex::new(&declared).expect("index");
    write("psxrs_cpu.h", declared.as_bytes());
    let functions = format!("void f_{ENTRY:x}(Cpu *c);\nvoid f_{SECOND:x}(Cpu *c);\n");
    write(
        crate::constants::compile::FUNCTIONS_HEADER,
        functions.as_bytes(),
    );
    let space = relinker::GuestSpace::default();
    let runtime = crate::lift::runtime::source(space).expect("runtime");
    write(crate::lift::runtime::SOURCE, runtime.as_bytes());
    let returns = "c->rip=lx_load(c,c->gpr[4],8);c->gpr[4]+=8;";
    let chunks = [
        // calls the second chunk, then returns
        (ENTRY, format!("f_{SECOND:x}(c);{returns}")),
        (SECOND, "c->gpr[0]=7;".to_owned()),
    ];
    let mut sources = Vec::new();
    for (index, (start, body)) in chunks.iter().enumerate() {
        let text = format!("#include \"psxrs_cpu.h\"\nvoid f_{start:x}(Cpu *c) {{{body}}}\n");
        let file = format!("generated/chunk_{index:05}.c");
        write(&file, text.as_bytes());
        sources.push(data.join(file));
    }
    let native = native();
    let functions: Vec<_> = chunks
        .iter()
        .map(|(start, _)| translator::decode_function("f", &[0x90, 0xc3], *start, start + 2))
        .collect::<Result<_, _>>()
        .expect("functions");
    // a table with a resume point, as a title with landing pads has
    let table = runner::function_table(&functions, &[ENTRY + 1].into(), &native);
    let point = format!("{{{:#x}ull,f_{ENTRY:x}}},", ENTRY + 1);
    assert!(table.contains(&point) && table.contains("int lx_return("));
    write("generated/functions.c", table.as_bytes());
    sources.push(data.join("generated/functions.c"));
    // one segment of 8 bytes at 0x1000, which holds the import's slot
    let mut module = b"PSXNAT3\0".to_vec();
    module.resize(24, 0);
    module.extend(1u32.to_le_bytes());
    module.extend(0x1000u64.to_le_bytes());
    module.extend(8u64.to_le_bytes());
    module.extend([0; 16 + 8]);
    write("module", &module);
    let mut source = runner::source(&native, ENTRY).expect("runner");
    if old {
        assert_eq!(source.matches("output(\"DONE").count(), 1);
        source = source.replace("output(\"DONE", "output(\"OLD");
        // in `FUNCTION`'s answer and in `INVOKE`'s
        assert_eq!(source.matches(HALTED).count(), 2);
        source = source.replace(HALTED, "");
    }
    write("runner.c", source.as_bytes());

    let clang = toolchain::clang().expect("clang");
    let identity = toolchain::identity(&clang).expect("identity");
    // the cache's temporary file is per process, and every test compiles the same sources
    static COMPILING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let turn = COMPILING.lock();
    let compiled = cache::compile(&clang, &identity, &data, sources, &index, 2);
    drop(turn);
    let objects = compiled.expect("compile").objects;
    let image = if split {
        let part = |index: usize, start| Part {
            name: format!("lift-part-{index:02}"),
            objects: vec![objects[index].clone()],
            functions: vec![start],
        };
        let parts = [part(0, ENTRY), part(1, SECOND)];
        let runtime = crate::lift::runtime::compile(&clang, &data, true).expect("runtime");
        split_link::link(&clang, &data, &parts, &objects[2], &runtime)
    } else {
        let runtime = crate::lift::runtime::compile(&clang, &data, false).expect("runtime");
        toolchain::link(&clang, &data, &[objects.as_slice(), &[runtime]].concat())
    };
    let image = hash::file(&image.expect("link")).expect("hash");
    let header = hash::bytes(declared.as_bytes());
    let record = LinkRecord::of(&data, &native, ENTRY, &identity).expect("record");
    let mut manifest = serde_json::json!({
        "functions": 0, "instructions": 0, "conservative_functions": 0,
        "conservative_instructions": 0, "excluded_weak_functions": 0,
        "excluded_weak_instructions": 0, "demand_functions": 0, "demand_instructions": 0,
        "exclusions": [], "proven_jump_table_targets": 0, "proven_only_functions": 0,
        "proven_only_instructions": 0, "chunks": 2, "objects": 3, "modules": [],
        "unsupported": [], "cache_hits": 0, "cache_misses": 0, "output_bytes": 0,
        "elapsed_ms": {}, "source": "a source that is not there"
    });
    let values = serde_json::to_value(&native).expect("values");
    for key in [
        "schema", "backend", "title_id", "imports", "exports", "runtime",
    ] {
        manifest[key] = values[key].clone();
    }
    manifest["imports"][0]["module"] = "".into();
    manifest["runtime_modules"] = values["modules"].clone();
    manifest["output_sha256"] = image.clone().into();
    manifest["hashes"] = serde_json::json!({"header": header, "output": image});
    let mut manifest: Manifest = serde_json::from_value(manifest).expect("manifest");
    manifest.link = recorded.then_some(record);
    publish::write_manifest(&data, &manifest).expect("manifest");

    let (player, host) = (root.join("Game.exe"), root.join("host.bin"));
    write("psxrs-lift-run.exe", b"the first host");
    for (path, text) in [
        (&player, "the first host"),
        (&host, "the next host"),
        (&root.join("psxrs.ini"), "the player's settings"),
        (&root.join("save.bin"), "a save"),
    ] {
        std::fs::write(path, text).expect("write");
    }
    Package {
        root,
        data,
        player,
        host,
    }
}

impl Package {
    pub fn relink(&self) -> Result<Option<usize>, String> {
        self.relink_with(Some(&self.player))
    }

    pub fn relink_with(&self, player: Option<&Path>) -> Result<Option<usize>, String> {
        self.relinked(player).map(|done| done.linked)
    }

    pub fn relinked(&self, player: Option<&Path>) -> Result<Relinked, String> {
        let request = Request {
            name: "Game",
            package: &self.data,
            player,
            host: &self.host,
        };
        run(&request, 2).map_err(|error| error.0)
    }

    pub fn manifest(&self) -> Manifest {
        let bytes = std::fs::read(self.data.join("manifest.json")).expect("manifest");
        serde_json::from_slice(&bytes).expect("manifest")
    }

    /// What the image prints, which must be the image the manifest names.
    pub fn play(&self) -> String {
        let image = self.data.join("lift-image.exe");
        let named = self.manifest().output_sha256;
        assert_eq!(hash::file(&image).expect("hash"), named);
        let output = Command::new(image)
            .env("PSXRS_X5_CONTINUE", "1")
            .stdin(Stdio::null())
            .output()
            .expect("run");
        let errors = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "{errors}");
        String::from_utf8_lossy(&output.stdout).into_owned()
    }
}
