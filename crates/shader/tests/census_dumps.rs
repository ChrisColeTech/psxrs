//! The shader census over real dumps. Opt-in: `PSXRS_SHADER_CENSUS` names a folder whose
//! sub-folders are titles (`P:\Games\PS4\DUMPS`). Every file is scanned, and every file inside
//! every `.pkg`. With `PSXRS_EVIDENCE=1` the summary is also written under
//! `docs/waves/evidence/` (counts only, no game bytes).

#![allow(clippy::expect_used, clippy::panic)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use package::services::probe::Opened;
use shader::{Census, Generation, mnemonic};

/// Inner package files larger than this are skipped and counted, not read into memory.
const INNER_FILE_LIMIT: u64 = 6 << 30;

#[derive(Default)]
struct Walk {
    files: u64,
    bytes: u64,
    files_with_programs: Vec<(String, u64)>,
    skipped: Vec<String>,
}

/// The title's census and the all-titles census, fed from one read of each file.
type Pair<'a> = (&'a mut Census, &'a mut Census);

fn scan(pair: &mut Pair<'_>, walk: &mut Walk, name: &str, bytes: &[u8]) {
    let census = &mut *pair.0;
    let before = census.records;
    census.add(Generation::Gfx7, bytes);
    pair.1.add(Generation::Gfx7, bytes);
    let census = &*pair.0;
    walk.files += 1;
    walk.bytes += bytes.len() as u64;
    if census.records > before {
        walk.files_with_programs
            .push((name.to_owned(), census.records - before));
    }
}

fn scan_package(census: &mut Pair<'_>, walk: &mut Walk, path: &Path) {
    let opened = match Opened::open(path) {
        Ok(opened) => opened,
        Err(error) => {
            walk.skipped.push(format!("{}: {error}", path.display()));
            return;
        }
    };
    let Opened::Pkg4(package) = &opened else {
        walk.skipped
            .push(format!("{}: not a PS4 package", path.display()));
        return;
    };
    for file in package.files() {
        let name = format!("{}!{}", path.display(), file.path);
        if file.size.cast_unsigned() > INNER_FILE_LIMIT {
            walk.skipped.push(format!("{name}: {} bytes", file.size));
            continue;
        }
        match opened.read(&file.path) {
            Ok(bytes) => scan(census, walk, &name, &bytes),
            Err(error) => walk.skipped.push(format!("{name}: {error}")),
        }
    }
}

fn scan_tree(census: &mut Pair<'_>, walk: &mut Walk, directory: &Path) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(directory)
        .expect("readable directory")
        .map(|entry| entry.expect("directory entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            scan_tree(census, walk, &path);
        } else if path.extension().is_some_and(|extension| extension == "pkg") {
            scan_package(census, walk, &path);
        } else {
            let bytes = std::fs::read(&path).expect("readable file");
            scan(census, walk, &path.display().to_string(), &bytes);
        }
    }
}

fn report(out: &mut String, title: &str, census: &Census, walk: &Walk) {
    writeln!(out, "\n== {title}").expect("write");
    writeln!(
        out,
        "files {} ({:.1} GiB), with programs {}, skipped {}",
        walk.files,
        walk.bytes as f64 / f64::from(1 << 30),
        walk.files_with_programs.len(),
        walk.skipped.len()
    )
    .expect("write");
    for (name, records) in walk.files_with_programs.iter().take(12) {
        let short = name.rsplit(['\\', '/']).next().unwrap_or(name);
        writeln!(out, "  {records:>5} records in {short}").expect("write");
    }
    for skipped in walk.skipped.iter().take(6) {
        writeln!(out, "  skipped {skipped}").expect("write");
    }
    writeln!(
        out,
        "records {}, unlocated {}, distinct programs {}, undecoded {} {:?}",
        census.records, census.unlocated, census.programs, census.undecoded, census.decode_errors
    )
    .expect("write");
    writeln!(
        out,
        "instructions {}, distinct opcodes {}, tail bytes {}",
        census.instructions,
        census.opcodes.len(),
        census.tail_bytes
    )
    .expect("write");
    writeln!(out, "type field vs exports: {:?}", census.kind_roles).expect("write");
    for (feature, programs) in &census.features {
        writeln!(out, "  {programs:>6} programs: {feature}").expect("write");
    }
}

fn opcode_table(out: &mut String, census: &Census) {
    let mut rows: Vec<_> = census.opcodes.iter().collect();
    rows.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    writeln!(out, "\n== opcodes, all titles, most used first").expect("write");
    for ((class, opcode), count) in rows {
        writeln!(out, "{count:>8}  {}", mnemonic(*class, *opcode)).expect("write");
    }
}

#[test]
fn census_of_every_title_under_the_dumps_folder_when_enabled() {
    let Some(root) = std::env::var_os("PSXRS_SHADER_CENSUS") else {
        return;
    };
    let mut titles: Vec<PathBuf> = std::fs::read_dir(&root)
        .expect("PSXRS_SHADER_CENSUS names a readable folder")
        .map(|entry| entry.expect("directory entry").path())
        .filter(|path| path.is_dir())
        .collect();
    titles.sort();
    let mut out = String::new();
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let host = std::env::var("COMPUTERNAME").unwrap_or_default();
    writeln!(
        out,
        "W-X7 shader census. command: PSXRS_SHADER_CENSUS={} PSXRS_EVIDENCE=1 cargo test \
         --release -p shader --test census_dumps -- --nocapture\nhost {host}, unix time \
         {seconds}. Counts only; decoder: shader::Census (gfx7).",
        Path::new(&root).display()
    )
    .expect("write");
    let mut total = Census::default();
    for title in &titles {
        let (mut census, mut walk) = (Census::default(), Walk::default());
        scan_tree(&mut (&mut census, &mut total), &mut walk, title);
        let name = title.file_name().expect("title folder").to_string_lossy();
        report(&mut out, &name, &census, &walk);
    }
    let all = "all titles (programs distinct across titles)";
    report(&mut out, all, &total, &Walk::default());
    opcode_table(&mut out, &total);
    writeln!(
        out,
        "\nverdict: {} distinct programs decoded to their end, {} not decoded, {} records \
         without code",
        total.programs, total.undecoded, total.unlocated
    )
    .expect("write");
    println!("{out}");
    if std::env::var_os("PSXRS_EVIDENCE").is_some() {
        let evidence = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/waves/evidence/x7-shader-census.txt");
        std::fs::write(evidence, out).expect("write evidence");
    }
    assert!(
        total.programs > 0,
        "no shader program found under the folder"
    );
}
