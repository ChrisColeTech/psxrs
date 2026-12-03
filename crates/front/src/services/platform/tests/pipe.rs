use super::*;
use std::sync::mpsc;
use std::time::Duration;

#[test]
fn real_pipe_server_terminates_modal_action_parser_and_empty_replies_before_disconnect() {
    let root = std::env::temp_dir().join(format!("front-pipe-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("directory");
    let logger = Logger::open(&root.join("run.log")).expect("log");
    for (index, (command, reply)) in [
        ("press Cross", crate::constants::actions::MODAL_INPUT),
        ("cheats", crate::constants::actions::CHEATS_UNAVAILABLE),
        ("status", "frame 42\nhelp true\n"),
        ("diagnostics", ""),
        ("unknown-fixture-command", "unused"),
    ]
    .into_iter()
    .enumerate()
    {
        let name = format!(r"\\.\pipe\psxrs_reply_test_{}_{index}", std::process::id());
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: a private test-only server name and live NUL-terminated string.
        let handle = unsafe {
            CreateNamedPipeW(
                wide.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                1,
                4096,
                4096,
                0,
                std::ptr::null(),
            )
        };
        assert_ne!(handle, INVALID_HANDLE_VALUE);
        let server = Pipe(handle);
        let (sender, receiver) = mpsc::channel();
        let log = logger.clone();
        let worker = std::thread::spawn(move || {
            // SAFETY: this thread owns the single server instance.
            let connected = unsafe { ConnectNamedPipe(server.0, std::ptr::null_mut()) };
            // SAFETY: last error immediately follows the connection call on this thread.
            assert!(connected != 0 || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED);
            handle_request(server, sender, log);
        });
        let responder = std::thread::spawn(move || {
            if let Ok(request) = receiver.recv_timeout(Duration::from_secs(2)) {
                request
                    .reply
                    .send(reply.to_owned())
                    .expect("reply receiver");
            }
        });
        let mut client = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&name)
            .expect("client");
        writeln!(client, "{command}").expect("request");
        let mut bytes = Vec::new();
        let result = client.read_to_end(&mut bytes);
        if let Err(error) = result {
            assert!(matches!(error.raw_os_error(), Some(109 | 233)), "{error}");
        }
        assert!(
            !bytes.is_empty() && bytes.ends_with(b"\n"),
            "{command}: {bytes:?}"
        );
        let expected = if command.starts_with("unknown") {
            format!("error: {}: {command}\n", control::UNKNOWN)
        } else if reply.is_empty() {
            format!("{}\n", control::INVALID_REPLY)
        } else {
            format!("{}\n", reply.trim_end())
        };
        assert_eq!(bytes, expected.as_bytes());
        drop(client);
        worker.join().expect("server");
        responder.join().expect("responder");
    }
    drop(logger);
    std::fs::remove_dir_all(root).expect("cleanup");
}
