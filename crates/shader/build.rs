use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::Write as _;
use std::path::PathBuf;

const GFX7_TABLE: &str = "data/gfx7_opcodes.tsv";
const GFX7_HEADER: &str = "class\tnumber\tmnemonic";
const GFX10_TABLE: &str = "data/gfx10_opcodes.tsv";
const GFX10_HEADER: &str = "class\tnumber\tmnemonic\toutput\tinputs\tflags";
/// How a width of one lane mask is written in the gfx10 table; `MASK_WIDTH` in the sources.
const MASK: &str = "m";
const MAXIMUM_INPUTS: usize = 3;

struct Row {
    number: u16,
    mnemonic: String,
    rest: Vec<String>,
}

type Classes = BTreeMap<String, Vec<Row>>;

/// Reads a table: its header, then rows with as many fields, no number twice in a class.
fn read(table: &str, header: &str) -> Result<Classes, Box<dyn Error>> {
    println!("cargo:rerun-if-changed={table}");
    let text = std::fs::read_to_string(table)?;
    let mut lines = text.lines();
    if lines.next() != Some(header) {
        return Err(format!("{table}: line 1 must be the header {header:?}").into());
    }
    let width = header.split('\t').count();
    let mut classes = Classes::new();
    for (index, line) in lines.enumerate() {
        let fields: Vec<&str> = line.split('\t').collect();
        let [class, number, mnemonic, rest @ ..] = fields.as_slice() else {
            return Err(format!("{table}: line {} needs {width} fields", index + 2).into());
        };
        if fields.len() != width {
            return Err(format!("{table}: line {} needs {width} fields", index + 2).into());
        }
        let number: u16 = number
            .parse()
            .map_err(|error| format!("{table}: line {} number: {error}", index + 2))?;
        let rows = classes.entry((*class).to_owned()).or_default();
        if rows.iter().any(|row| row.number == number) {
            return Err(format!("{table}: line {} repeats {class} {number}", index + 2).into());
        }
        rows.push(Row {
            number,
            mnemonic: (*mnemonic).to_owned(),
            rest: rest.iter().map(|field| (*field).to_owned()).collect(),
        });
    }
    Ok(classes)
}

/// One module of opcode constants per class.
fn constants(output: &mut String, classes: &Classes) -> Result<(), Box<dyn Error>> {
    for (class, rows) in classes {
        writeln!(output, "#[allow(dead_code)]\npub mod {class} {{")?;
        for row in rows {
            let name = row.mnemonic.to_uppercase();
            writeln!(output, "    pub const {name}: u16 = {};", row.number)?;
        }
        writeln!(output, "}}")?;
    }
    Ok(())
}

fn gfx7() -> Result<String, Box<dyn Error>> {
    let classes = read(GFX7_TABLE, GFX7_HEADER)?;
    let mut output = String::new();
    writeln!(output, "pub const OPCODE_NAMES: &[(&str, u16, &str)] = &[")?;
    for (class, rows) in &classes {
        for row in rows {
            writeln!(
                output,
                "    ({class:?}, {}, {:?}),",
                row.number, row.mnemonic
            )?;
        }
    }
    writeln!(output, "];")?;
    constants(&mut output, &classes)?;
    Ok(output)
}

/// A register width: `-` for no operand, `m` for a lane mask, otherwise a dword count.
fn width(field: &str) -> Result<String, Box<dyn Error>> {
    match field {
        "-" => Ok("0".to_owned()),
        MASK => Ok("MASK_WIDTH".to_owned()),
        dwords => Ok(dwords.parse::<u8>()?.to_string()),
    }
}

fn gfx10() -> Result<String, Box<dyn Error>> {
    let classes = read(GFX10_TABLE, GFX10_HEADER)?;
    let mut output = String::from("pub static OPERATIONS: &[Operation] = &[\n");
    for (class, rows) in &classes {
        for row in rows {
            let [destination, sources, flags] = row.rest.as_slice() else {
                return Err(format!("{GFX10_TABLE}: {} lacks fields", row.mnemonic).into());
            };
            let mut inputs = sources
                .split(' ')
                .map(width)
                .collect::<Result<Vec<_>, _>>()?;
            if inputs.len() > MAXIMUM_INPUTS {
                return Err(format!("{GFX10_TABLE}: {} has too many inputs", row.mnemonic).into());
            }
            inputs.resize(MAXIMUM_INPUTS, "0".to_owned());
            writeln!(
                output,
                "    Operation {{ class: {class:?}, number: {}, mnemonic: {:?}, output: {}, \
                 inputs: [{}], flags: {:?} }},",
                row.number,
                row.mnemonic,
                width(destination)?,
                inputs.join(", "),
                flags
            )?;
        }
    }
    output.push_str("];\n");
    constants(&mut output, &classes)?;
    Ok(output)
}

fn main() -> Result<(), Box<dyn Error>> {
    let directory = PathBuf::from(std::env::var("OUT_DIR")?);
    std::fs::write(directory.join("opcodes.rs"), gfx7()?)?;
    std::fs::write(directory.join("gfx10_opcodes.rs"), gfx10()?)?;
    Ok(())
}
