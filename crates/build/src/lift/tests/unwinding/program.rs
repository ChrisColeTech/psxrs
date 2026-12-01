//! Compiles the guest program for the System V ABI, and lifts it as a build does: with the
//! loader's parser, code discovery and landing pads, and the build's `setjmp` calls.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use loader::analysis::{cfg, cross_jumps::direct_target, exceptions};
use translator::{DecodedFunction, JumpTable};

use crate::lift::resume_points::{Module, ResumeCounts};

fn table(table: &loader::model::LiftTable) -> JumpTable {
    JumpTable {
        branch: table.jump,
        table: table.table,
        targets: table.targets.clone(),
    }
}

const BASE: u64 = 0x1_5000_0000;
/// Without jump tables: they have tests of their own, and the loader does not prove the one clang
/// makes for the unwinder's `run`.
#[rustfmt::skip]
const FLAGS: [&str; 11] = ["-fno-jump-tables","--target=x86_64-linux-gnu", "-O2", "-fPIC", "-fvisibility=hidden",
    "-ffreestanding", "-fno-stack-protector", "-fno-vectorize", "-fno-slp-vectorize",
    "-fomit-frame-pointer", "-c"];

/// Runs a command in `root`, stopped at `seconds`; its exit code (none if stopped) and output.
pub fn bounded(command: &mut Command, root: &Path, seconds: u64) -> (Option<i32>, String) {
    let log = root.join("command.txt");
    let file = std::fs::File::create(&log).unwrap();
    let command = command.current_dir(root).stdin(Stdio::null());
    let command = command.stdout(file.try_clone().unwrap()).stderr(file);
    let mut child = command.spawn().unwrap();
    let started = Instant::now();
    let code = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status.code();
        }
        if started.elapsed() > Duration::from_secs(seconds) {
            child.kill().unwrap();
            child.wait().unwrap();
            break None;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let text = String::from_utf8_lossy(&std::fs::read(&log).unwrap()).replace('\r', "");
    (code, text)
}

pub fn tool(path: &Path, root: &Path, arguments: &[&str]) -> String {
    let (code, text) = bounded(Command::new(path).args(arguments), root, 120);
    assert_eq!(code, Some(0), "{arguments:?}: {text}");
    text
}

pub struct Program {
    symbols: BTreeMap<String, u64>,
    image: Vec<u8>,
    code: BTreeMap<u64, usize>,
    tables: Vec<JumpTable>,
    roots: BTreeSet<u64>,
    pub points: BTreeSet<u64>,
    pub pads: usize,
}

impl Program {
    /// Builds it in `root`, and writes `guest.h`: its image and entry, for both harnesses.
    pub fn build(clang: &Path, root: &Path) -> Self {
        let write = |name: &str, text: &str| std::fs::write(root.join(name), text).unwrap();
        write("cases.cpp", include_str!("cases.cpp"));
        write("unwinder.c", include_str!("unwinder.c"));
        write("guest.ld", include_str!("guest.ld"));
        // The red zone stays on, as in the titles.
        let cpp = ["-fexceptions", "-fcxx-exceptions", "-frtti", "cases.cpp"];
        tool(
            clang,
            root,
            &[&FLAGS[..], &cpp[..], &["-o", "cases.o"]].concat(),
        );
        let c = ["-fno-asynchronous-unwind-tables", "unwinder.c"];
        tool(
            clang,
            root,
            &[&FLAGS[..], &c[..], &["-o", "unwinder.o"]].concat(),
        );
        let beside = |name| clang.with_file_name(name);
        #[rustfmt::skip]
        let link = ["cases.o", "unwinder.o", "-T", "guest.ld", "--eh-frame-hdr", "-static", "-o",
            "guest.elf"];
        tool(&beside("ld.lld.exe"), root, &link);
        let names = tool(&beside("llvm-nm.exe"), root, &["guest.elf"]);
        let symbols = names.lines().filter_map(|line| {
            let mut words = line.split(' ');
            let address = u64::from_str_radix(words.next()?, 16).ok()?;
            let code = words.next()?.eq_ignore_ascii_case("t");
            code.then(|| (words.next().unwrap().to_owned(), address))
        });
        let symbols: BTreeMap<String, u64> = symbols.collect();
        let mut elf = std::fs::read(root.join("guest.elf")).unwrap();
        // The loader reads only SCE's kinds of ELF file.
        elf[16..18].copy_from_slice(&0xfe00u16.to_le_bytes());
        let parsed = loader::formats::parse("guest.elf", &elf).unwrap();
        let (base, image) =
            loader::formats::virtual_image::virtual_image("guest.elf", &parsed, &elf).unwrap();
        assert_eq!(base, BASE);
        let seeds: Vec<u64> = symbols.values().copied().collect();
        let strong = cfg::analyze_strong(&parsed, &elf, &seeds).unwrap();
        let found = exceptions::landing_pads(&parsed);
        assert!(found.rejected.is_empty());
        let points = found.pads;
        let bytes: Vec<_> = image.iter().map(u8::to_string).collect();
        let (bytes, entry) = (bytes.join(","), symbols["guest_case"]);
        write(
            "guest.h",
            &format!(
                "#define GUEST_BASE {BASE:#x}ull\n#define GUEST_SIZE 0x100000ull\n\
                 #define GUEST_ENTRY {entry:#x}ull\n\
                 static const unsigned char guest_image[]={{{bytes}}};\n"
            ),
        );
        Self {
            tables: strong.tables.values().map(table).collect(),
            code: strong.code_extents,
            roots: strong.functions,
            pads: points.len(),
            symbols,
            image,
            points,
        }
    }

    pub fn symbol(&self, name: &str) -> u64 {
        self.symbols[name]
    }

    /// The proven tables of the jumps among a function's instructions.
    fn tables_in(&self, code: &[(u64, Vec<u8>)]) -> Vec<JumpTable> {
        let holds = |table: &&JumpTable| code.iter().any(|(at, _)| *at == table.branch);
        self.tables.iter().filter(holds).cloned().collect()
    }

    /// Its functions. With `pieces`, every eighth instruction also starts one, as the loader
    /// starts one where a jump enters a function's body.
    pub fn functions(&mut self, pieces: bool) -> Vec<DecodedFunction> {
        let mut roots = self.roots.clone();
        if pieces {
            roots.extend(self.code.keys().step_by(8));
            // As the loader does: a jump or a switch case never enters a piece's middle.
            let cases = self.tables.iter().flat_map(|table| &table.targets);
            roots.extend(cases.filter(|target| self.code.contains_key(target)));
            for (&address, &size) in &self.code {
                let at = (address - BASE) as usize;
                let target = direct_target(address, &self.image[at..at + size]);
                roots.extend(target.filter(|target| self.code.contains_key(target)));
            }
        }
        let mut owned = BTreeMap::<u64, Vec<(u64, Vec<u8>)>>::new();
        for (&address, &size) in &self.code {
            let at = (address - BASE) as usize;
            let root = *roots.range(..=address).next_back().unwrap();
            let bytes = self.image[at..at + size].to_vec();
            owned.entry(root).or_default().push((address, bytes));
        }
        let functions: Vec<_> = owned
            .iter()
            .map(|(start, code)| {
                translator::decode_instruction_extents("guest", *start, code, 0)
                    .unwrap()
                    .with_image(BASE, self.image.clone().into())
                    .with_tables(self.tables_in(code))
            })
            .collect();
        let module = Module {
            image_base: BASE,
            image: &self.image,
            setjmp_slots: BTreeSet::new(),
            setjmps: &[self.symbol("guest_setjmp")].into(),
        };
        let mut counts = ResumeCounts::default();
        for function in &functions {
            module.add(function, &mut self.points, &mut counts);
        }
        // set_and_leap, set_and_tail, set_and_fly, restores_controls, guest_low and guest_case
        assert_eq!((counts.setjmp_calls, counts.setjmp_unlisted), (6, 0));
        functions
    }
}
