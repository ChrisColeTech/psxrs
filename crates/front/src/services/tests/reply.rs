use super::*;
use crate::constants::{actions, control, test_run};

#[derive(Default)]
struct ShortWriter {
    bytes: Vec<u8>,
    flushed: bool,
}
impl Write for ShortWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let count = bytes.len().min(3);
        self.bytes.extend_from_slice(&bytes[..count]);
        Ok(count)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.flushed = true;
        Ok(())
    }
}

#[test]
fn every_action_and_error_payload_has_a_nonempty_complete_wire_reply() {
    for reply in [
        actions::MODAL_INPUT,
        actions::HELP_OPEN,
        actions::HELP_CLOSE,
        actions::HELP_ERROR,
        actions::TEST_UI,
        actions::CHEATS_UNAVAILABLE,
        actions::RECORD_UNAVAILABLE,
        test_run::FOCUS_REFUSED,
        control::HELP,
        "error: shell is closing\n",
        "error: command timed out\n",
        "quitting\n",
        "frame 42\nhelp true\n",
        "fullscreen 1; saved\r\n\n",
        "C:\\captures\\frame.png",
    ] {
        let mut output = ShortWriter::default();
        write(&mut output, reply).expect("write");
        assert!(output.flushed);
        assert_eq!(
            String::from_utf8(output.bytes).expect("UTF-8"),
            format!("{}\n", reply.trim_end_matches(['\r', '\n']))
        );
    }
    for reply in ["", "\n", " \r\n", "ok\0hidden"] {
        let mut bytes = Vec::new();
        write(&mut bytes, reply).expect("named failure");
        assert_eq!(bytes, format!("{INVALID_REPLY}\n").as_bytes());
    }
}

#[test]
fn write_and_flush_failures_are_propagated() {
    struct Failed(bool);
    impl Write for Failed {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            if self.0 {
                Err(io::ErrorKind::BrokenPipe.into())
            } else {
                Ok(data.len())
            }
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
    }
    for fail_write in [true, false] {
        assert_eq!(
            write(&mut Failed(fail_write), actions::MODAL_INPUT)
                .expect_err("failure")
                .kind(),
            io::ErrorKind::BrokenPipe
        );
    }
}
