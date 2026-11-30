#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::Path;

use iced_x86::{Decoder, DecoderOptions};
use translator::{InstructionSupport, instruction_support};

const SENRAN: &str = r"P:\Games\PS4\DUMPS\Senran Kagura Estival Versus [CUSA03235]\CUSA03235";
const INFAMOUS: &str = r"P:\Games\PS4\RECOMPS\inFAMOUS-Second-Son\CUSA00223";
const GTA_FOLDER: &str = r"E:\Games\PS5\Grand Theft Auto VI PPSA38500 v01.002.001";
const GTA_PACKAGE: &str = r"E:\Games\PS5\Grand Theft Auto VI PPSA38500 v01.002.001.pkg";

#[test]
fn owned_executable_census_gate() {
    if std::env::var_os("PSXRS_L2_CENSUS").is_none() {
        return;
    }
    let senran = scan(Path::new(SENRAN));
    let infamous = scan(Path::new(INFAMOUS));
    let gta_folder = scan(Path::new(GTA_FOLDER));
    let gta_package = scan(Path::new(GTA_PACKAGE));
    print_report("senran", &senran);
    print_report("infamous", &infamous);
    print_report("gta_folder", &gta_folder);
    print_report("gta_package", &gta_package);
    assert_eq!(gta_folder, gta_package, "GTA package/folder census differs");
    assert!(senran.implemented > 0 && infamous.implemented > 0 && gta_folder.implemented > 0);
    assert_eq!(senran.invalid, 0);
    assert_eq!(infamous.invalid, 0);
    assert_eq!(gta_folder.invalid, 0);
    assert!(senran.unsupported_names.is_empty());
    assert!(infamous.unsupported_names.is_empty());
    assert_eq!(gta_folder.unsupported_names, expected_gta_unsupported());
}

fn expected_gta_unsupported() -> BTreeMap<String, u64> {
    [
        ("unsupported_aesdec", 182),
        ("unsupported_aesdeclast", 14),
        ("unsupported_aesenc", 559),
        ("unsupported_aesenclast", 43),
        ("unsupported_aeskeygenassist", 31),
        ("unsupported_pclmulqdq", 171),
        ("unsupported_sha256msg1", 48),
        ("unsupported_sha256msg2", 48),
        ("unsupported_sha256rnds2", 128),
        ("unsupported_vaesenc", 962),
        ("unsupported_vaesenclast", 74),
        ("unsupported_vaesimc", 13),
        ("unsupported_vpclmulqdq", 435),
    ]
    .into_iter()
    .map(|(name, count)| (name.to_owned(), count))
    .collect()
}

#[derive(Debug, Default, Eq, PartialEq)]
struct Report {
    implemented: u64,
    unsupported: u64,
    invalid: u64,
    unsupported_names: BTreeMap<String, u64>,
}

fn scan(path: &Path) -> Report {
    let source = package::open_executables(path).unwrap();
    let mut report = Report::default();
    for file in source.files {
        let image = loader::formats::parse(&file.path, &file.bytes).unwrap();
        for segment in image
            .segments
            .into_iter()
            .filter(|segment| segment.executable())
        {
            let start = segment.offset as usize;
            let end = start + segment.file_size as usize;
            let mut decoder = Decoder::with_ip(
                64,
                &file.bytes[start..end],
                segment.address,
                DecoderOptions::NONE,
            );
            while decoder.can_decode() {
                let instruction = decoder.decode();
                if instruction.is_invalid() {
                    break;
                }
                if !is_l2(&instruction) {
                    continue;
                }
                match instruction_support(&instruction) {
                    InstructionSupport::Implemented => report.implemented += 1,
                    InstructionSupport::NamedUnsupported(name) => {
                        report.unsupported += 1;
                        *report.unsupported_names.entry(name).or_default() += 1;
                    }
                    InstructionSupport::Invalid(name) => {
                        report.invalid += 1;
                        *report.unsupported_names.entry(name).or_default() += 1;
                    }
                }
            }
        }
    }
    report
}

fn is_l2(instruction: &iced_x86::Instruction) -> bool {
    let mnemonic = format!("{:?}", instruction.mnemonic());
    if mnemonic.starts_with('F') || matches!(mnemonic.as_str(), "Emms" | "Ldmxcsr" | "Stmxcsr") {
        return true;
    }
    (0..instruction.op_count()).any(|operand| {
        let register = format!("{:?}", instruction.op_register(operand));
        register.starts_with("XMM") || register.starts_with("YMM") || register.starts_with("MM")
    })
}

fn print_report(name: &str, report: &Report) {
    println!(
        "{name}: implemented={} named_unsupported={} invalid={}",
        report.implemented, report.unsupported, report.invalid
    );
    for (instruction, count) in &report.unsupported_names {
        println!("{name}: {instruction}={count}");
    }
}
