use super::super::{Pipe, handle_request};
use super::{Command, Kind, Report, Request, Stage, Trace, UI, dispatch, stage, tick};
use crate::model::VideoFrame;
use crate::services::platform::capture;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{Receiver, channel, sync_channel};
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(2);

fn setup() -> (Pipe, Receiver<Request>, Receiver<Report>) {
    let (sender, commands) = channel();
    let (trace, reports) = Trace::new();
    UI.set(Some(trace.clone()));
    tick();
    let pipe = Pipe {
        sender,
        trace: Some(trace),
    };
    (pipe, commands, reports)
}

fn pair(line: &str) -> (UnixStream, UnixStream) {
    let (mut client, server) = UnixStream::pair().unwrap();
    client.set_read_timeout(Some(LIMIT)).unwrap();
    writeln!(client, "{line}").unwrap();
    (client, server)
}

fn read(mut client: UnixStream) -> String {
    let mut text = String::new();
    client.read_to_string(&mut text).unwrap();
    text
}

fn timeout(pipe: &Pipe, line: &str) {
    let (client, server) = pair(line);
    handle_request(server, pipe.clone(), Duration::ZERO, |_| {});
    assert_eq!(read(client), "error: command timed out\n");
}

#[test]
fn queued_capture_times_out_but_still_runs_and_cannot_reply_to_quit() {
    let (pipe, commands, reports) = setup();
    timeout(&pipe, "capture a.png");
    let first: Vec<_> = reports.try_iter().collect();
    let expired = first.iter().find(|r| r.event == "timeout").unwrap();
    assert_eq!((expired.id, expired.last, expired.phase), (1, 0, "idle"));

    let (client, server) = pair("quit");
    let worker = std::thread::spawn(move || handle_request(server, pipe, LIMIT, |_| {}));
    dispatch(commands.recv_timeout(LIMIT).unwrap(), |command| {
        assert!(matches!(command, Command::Capture(_)));
        "late capture\n".into()
    });
    dispatch(commands.recv_timeout(LIMIT).unwrap(), |command| {
        assert!(matches!(command, Command::Quit));
        "quitting\n".into()
    });
    worker.join().unwrap();
    assert_eq!(read(client), "quitting\n");
    let events: Vec<_> = reports.try_iter().map(|r| (r.id, r.event)).collect();
    assert!(events.contains(&(1, "receiver_gone")));
    assert!(events.contains(&(2, "dequeue")));
    assert!(events.contains(&(2, "written")));
}

#[test]
fn worker_reports_which_capture_stage_blocks_a_later_command() {
    let (pipe, commands, reports) = setup();
    let (client, server) = pair("capture a.png");
    let capture_pipe = pipe.clone();
    let worker = std::thread::spawn(move || handle_request(server, capture_pipe, LIMIT, |_| {}));
    let probe = |line: &'static str| {
        std::thread::scope(|scope| {
            scope.spawn(|| timeout(&pipe, line));
        });
    };
    dispatch(commands.recv_timeout(LIMIT).unwrap(), |_| {
        capture::save(
            || {
                probe("status");
                Some(VideoFrame {
                    width: 1,
                    height: 1,
                    bgra: vec![1, 2, 3, 4],
                })
            },
            |frame| {
                assert_eq!(frame.bgra, [1, 2, 3, 4]);
                probe("status");
                Ok(())
            },
        )
        .unwrap();
        stage(Stage::Feedback);
        probe("quit");
        "a.png".into()
    });
    worker.join().unwrap();
    assert_eq!(read(client), "a.png\n");
    let blocked: Vec<_> = reports
        .try_iter()
        .filter(|r| r.event == "timeout")
        .map(|r| (r.id, r.kind, r.last, r.phase))
        .collect();
    assert_eq!(
        blocked,
        [
            (2, Kind::Status, 1, "host"),
            (3, Kind::Status, 1, "png"),
            (4, Kind::Quit, 1, "feedback")
        ]
    );
}

#[test]
fn abandoned_socket_is_not_a_dispatch_timeout() {
    let (pipe, commands, reports) = setup();
    let (client, server) = pair("quit");
    drop(client);
    let worker = std::thread::spawn(move || handle_request(server, pipe, LIMIT, |_| {}));
    dispatch(commands.recv_timeout(LIMIT).unwrap(), |_| "quitting".into());
    worker.join().unwrap();
    let events: Vec<_> = reports.try_iter().map(|r| r.event).collect();
    assert!(events.contains(&"reply"));
    assert!(events.contains(&"write_failed"));
    assert!(!events.contains(&"timeout"));
}

#[test]
fn disconnected_reply_channel_keeps_the_legacy_wire_error() {
    let (pipe, commands, reports) = setup();
    let (client, server) = pair("status");
    let worker = std::thread::spawn(move || handle_request(server, pipe, LIMIT, |_| {}));
    drop(commands.recv_timeout(LIMIT).unwrap());
    worker.join().unwrap();
    assert_eq!(read(client), "error: command timed out\n");
    assert_eq!(reports.try_recv().unwrap().event, "disconnected");
}

#[test]
fn closed_shell_keeps_the_id_through_the_socket_write() {
    let (pipe, commands, reports) = setup();
    drop(commands);
    let (client, server) = pair("quit");
    handle_request(server, pipe, LIMIT, |_| {});
    assert_eq!(read(client), "error: shell is closing\n");
    let events: Vec<_> = reports.try_iter().map(|r| (r.id, r.event)).collect();
    assert_eq!(events, [(1, "enqueue"), (1, "closed"), (1, "written")]);
}

#[test]
fn synthetic_release_takes_a_fifo_position_without_a_false_abandonment() {
    let (pipe, commands, reports) = setup();
    let (reply, _) = sync_channel(1);
    let command = crate::services::control::parse("release Circle").unwrap();
    pipe.post(Request { command, reply }, Kind::Followup)
        .unwrap();
    dispatch(commands.recv_timeout(LIMIT).unwrap(), |_| "released".into());
    assert!(reports.try_recv().is_err());
    timeout(&pipe, "quit");
    let r = reports.try_recv().unwrap();
    assert_eq!((r.id, r.last, r.phase), (2, 1, "returned"));
}

#[test]
fn disabled_mode_preserves_multiline_reply_and_status_is_quiet() {
    for enabled in [true, false] {
        let (mut pipe, commands, reports) = setup();
        if !enabled {
            UI.set(None);
            pipe.trace = None;
        }
        let (client, server) = pair(if enabled { "status" } else { "capture a.png" });
        let worker = std::thread::spawn(move || handle_request(server, pipe, LIMIT, |_| {}));
        dispatch(commands.recv_timeout(LIMIT).unwrap(), |_| {
            "one\ntwo\n\n".into()
        });
        worker.join().unwrap();
        assert_eq!(read(client), "one\ntwo\n");
        assert!(reports.try_recv().is_err());
    }
}

#[test]
fn stalled_sink_and_capture_budget_do_not_consume_quit_or_fault_allowances() {
    let (trace, reports) = Trace::new();
    for id in 1..=3000 {
        trace.note(id, Kind::Capture, "enqueue");
    }
    assert_eq!(reports.try_iter().count(), 128);
    trace.note(3001, Kind::Capture, "enqueue");
    trace.note(3002, Kind::Status, "timeout");
    trace.note(3003, Kind::Quit, "enqueue");
    let ids: Vec<_> = reports.try_iter().map(|r| r.id).collect();
    assert_eq!(ids, [3002, 3003]);
}
