use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::Write as _;
use std::path::PathBuf;

const TABLE: &str = "data/gfx7_opcodes.tsv";
const HEADER: &str = "class\tnumber\tmnemonic";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed={TABLE}");
    let text = std::fs::read_to_string(TABLE)?;
    let mut lines = text.lines();
    if lines.next() != Some(HEADER) {
        return Err(format!("{TABLE}: line 1 must be the header {HEADER:?}").into());
    }
    let mut classes: BTreeMap<String, Vec<(u16, String)>> = BTreeMap::new();
    for (index, line) in lines.enumerate() {
        let fields: Vec<&str> = line.split('\t').collect();
        let [class, number, mnemonic] = fields.as_slice() else {
            return Err(format!("{TABLE}: line {} needs three fields", index + 2).into());
        };
        let number: u16 = number
            .parse()
            .map_err(|error| format!("{TABLE}: line {} number: {error}", index + 2))?;
        let rows = classes.entry((*class).to_owned()).or_default();
        if rows.iter().any(|(existing, _)| *existing == number) {
            return Err(format!("{TABLE}: line {} repeats {class} {number}", index + 2).into());
        }
        rows.push((number, (*mnemonic).to_owned()));
    }
    let mut output = String::new();
    writeln!(output, "pub const OPCODE_NAMES: &[(&str, u16, &str)] = &[")?;
    for (class, rows) in &classes {
        for (number, mnemonic) in rows {
            writeln!(output, "    ({class:?}, {number}, {mnemonic:?}),")?;
        }
    }
    writeln!(output, "];")?;
    for (class, rows) in &classes {
        writeln!(output, "#[allow(dead_code)]\npub mod {class} {{")?;
        for (number, mnemonic) in rows {
            let name = mnemonic.to_uppercase();
            writeln!(output, "    pub const {name}: u16 = {number};")?;
        }
        writeln!(output, "}}")?;
    }
    let directory = PathBuf::from(std::env::var("OUT_DIR")?);
    std::fs::write(directory.join("opcodes.rs"), output)?;
    Ok(())
}
