use std::io::Write;

use os::Value;

use super::{Site, import_line, start_line, thread_line, write_to};

/// A sink that keeps every write call apart, as a log shared with another process sees them.
#[derive(Default)]
struct Calls(Vec<Vec<u8>>);

impl Write for Calls {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.push(bytes.to_vec());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn site() -> Site {
    Site {
        caller: 0x1_4086_01b5,
        thread: 1,
        integers: [0x2_20be_6c10, 0x28, 0x2_2c3e_5208, 4, 5, 6],
        stack: [0x2_201c_cd00, 0x2_2c3e_5200],
    }
}

/// A trace line reaches the log in one write. Formatting straight into the sink, as `eprintln!`
/// does, hands it over piece by piece, and the runner's exception report (written by another
/// process to the same log) landed between the pieces (W-X6: the fault line of Neptunia x SK
/// had to be read character by character).
#[test]
fn a_trace_line_is_one_write() {
    let line = import_line(
        "libSceGnmDriver",
        "5uFKckiJYRM",
        &site(),
        &Ok(Value::Integer(0)),
    );
    let mut whole = Calls::default();
    write_to(&mut whole, &line).expect("write");
    assert_eq!(whole.0, [line.as_bytes().to_vec()]);

    let mut pieces = Calls::default();
    let (library, caller) = ("libSceGnmDriver", 0x1_4086_01b5u64);
    write!(pieces, "lift import: {library} caller={caller:#x}").expect("write");
    assert!(pieces.0.len() > 1, "formatting into the sink is piecewise");
}

/// Each line is whole: one newline, at its end, and the fields a reader looks for.
#[test]
fn trace_lines_are_whole_lines() {
    let import = import_line(
        "libSceGnmDriver",
        "5uFKckiJYRM",
        &site(),
        &Ok(Value::Integer(0)),
    );
    assert_eq!(
        import,
        "lift import: libSceGnmDriver:5uFKckiJYRM caller=0x1408601b5 thread=1 \
         args=0x220be6c10,0x28,0x22c3e5208,0x4,0x5,0x6 stack=0x2201ccd00,0x22c3e5200 \
         result=Ok(Integer(0))\n"
    );
    let start = start_line("libkernel", "WKAXJ4XBPQ4", &site());
    assert_eq!(
        start,
        "lift import start: libkernel:WKAXJ4XBPQ4 caller=0x1408601b5 thread=1\n"
    );
    let thread = thread_line("6UgtwV+0zb4", 2, &Ok(Value::Integer(0)));
    for line in [import, start, thread] {
        assert_eq!(line.find('\n'), Some(line.len() - 1));
    }
}
