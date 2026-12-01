#![allow(clippy::unwrap_used)]

//! Does a title's code depend on what the lift drops after a call (W-LIFT5)? The lifted caller
//! keeps its own rbx, rbp, r12 to r15 and flags.
//!
//! Opt-in (`PSXRS_CALL_SEARCH=<title>=<path>`): searches one title, over the same extents a build
//! translates, and writes each place found with its disassembly to
//! `target/call-search/<title>.txt`. Nothing is compiled. `PSXRS_CALL_SEARCH_SHOW=<hex>,<hex>`
//! adds the instructions at those addresses, in every module that has them. The default run
//! checks the search on short functions.

mod flags;
mod moves;
mod nonlocal;
mod pieces;
mod program;
mod registers;
mod report;
mod state;
mod synthetic;

use std::path::Path;
use std::time::{Duration, Instant};

use program::Code;

const LIMIT: Duration = Duration::from_secs(20 * 60);

#[test]
fn a_title_call_search() {
    let Ok(request) = std::env::var("PSXRS_CALL_SEARCH") else {
        return;
    };
    std::thread::spawn(|| {
        std::thread::sleep(LIMIT);
        eprintln!("the search reached its time limit");
        std::process::exit(3);
    });
    let (title, path) = request.split_once('=').unwrap();
    let started = Instant::now();
    let path = Path::new(path);
    let program = loader::load_lift_program(path).unwrap();
    let source = package::open_executables(path).unwrap();
    println!("{title}: loaded in {:?}", started.elapsed());
    let mut text = String::new();
    for module in &program.modules {
        let file = source.files.iter().find(|f| f.path == module.path).unwrap();
        let image = loader::formats::parse(&file.path, &file.bytes).unwrap();
        let (code, in_data) = Code::of_module(module, &image, &file.bytes);
        let (exits, searched) = registers::search(&code);
        let (found, counts) = report::registers(&code, &exits);
        let (flags_found, flag_counts) = report::flags(&code);
        let (pieces, piece_counts) = pieces::report(module, &code);
        let nonlocal = nonlocal::report(&code, module, &image, &file.bytes);
        let summary = format!(
            "{} {}\n  instructions={} functions={} entries={} searched={} never return={} \
             demand roots in data, not searched={in_data}\n\
             {counts}{flag_counts}{piece_counts}{nonlocal}",
            module.path,
            module.sha256,
            code.instructions.len(),
            code.roots.len(),
            code.entries.len(),
            searched.len(),
            code.never_return.len(),
        );
        println!("{summary}");
        if let Ok(addresses) = std::env::var("PSXRS_CALL_SEARCH_SHOW") {
            text += &report::shown(&code, &addresses);
            text += &report::slots(module, &image, &addresses);
        }
        text += &format!("{summary}{found}{flags_found}{pieces}");
    }
    println!("{title}: searched in {:?}", started.elapsed());
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/call-search");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(format!("{title}.txt")), text).unwrap();
}
