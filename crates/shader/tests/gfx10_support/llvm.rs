//! Runs `llvm-mc` over a program's bytes.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use shader::gfx10::WaveSize;

/// The only gfx10.1 target LLVM has with the console's ray-tracing additions.
pub const TARGET: &str = "gfx1013";
const DEFAULT_PATH: &str = r"C:\msys64\clang64\bin\llvm-mc.exe";
const ENCODING: &str = "encoding: [";

pub struct Line {
    pub text: String,
    /// The instruction's bytes as LLVM encodes what it decoded.
    pub bytes: Vec<u8>,
}

pub struct Listing {
    pub lines: Vec<Line>,
    /// How many dwords LLVM could not decode.
    pub undecoded: usize,
}

fn parse(line: &str) -> Option<Line> {
    let (text, encoding) = line.split_once(ENCODING)?;
    let text = text.trim_end().trim_end_matches([';', '/']);
    let bytes = encoding
        .trim_end()
        .trim_end_matches(']')
        .split(',')
        .map(|byte| u8::from_str_radix(byte.trim_start_matches("0x"), 16).expect("a byte"))
        .collect();
    Some(Line {
        text: text.split_whitespace().collect::<Vec<_>>().join(" "),
        bytes,
    })
}

/// Disassembles `code` with `llvm-mc` (`PSXRS_LLVM_MC`, or the MSYS2 install).
pub fn disassemble(wave: WaveSize, code: &[u8]) -> Listing {
    let path = std::env::var_os("PSXRS_LLVM_MC").map_or_else(|| DEFAULT_PATH.into(), PathBuf::from);
    let mut child = Command::new(&path)
        .args(["--disassemble", "--show-encoding", "-triple=amdgcn"])
        .arg(format!("-mcpu={TARGET}"))
        .arg(format!("-mattr=+wavefrontsize{}", wave.lanes()))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let input: String = code.iter().map(|byte| format!("0x{byte:02x} ")).collect();
    let mut pipe = child.stdin.take().expect("stdin");
    // LLVM reads its whole input before it prints anything, so this cannot block.
    pipe.write_all(input.as_bytes()).expect("write code");
    drop(pipe);
    let output = child.wait_with_output().expect("run llvm-mc");
    let messages = String::from_utf8(output.stderr).expect("messages");
    let undecoded = messages.matches("invalid instruction encoding").count();
    let mentioned = messages.matches("warning:").count() + messages.matches("error:").count();
    assert_eq!(undecoded, mentioned, "{messages}");
    let text = String::from_utf8(output.stdout).expect("listing");
    Listing {
        lines: text.lines().filter_map(parse).collect(),
        undecoded,
    }
}
