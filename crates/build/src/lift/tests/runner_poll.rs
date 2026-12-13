//! Real Windows runner, real translated clock loop and shared mapping, no device.
use super::Runner;
use crate::cli::lift_run::graphics;
use crate::constants::slots as words;
use crate::services::platform::Slots;
use std::sync::Arc;
use std::time::Duration;
use translator::{EmitOptions, decode_function, emit_chunks};

fn guest(bytes: &[u8]) -> String {
    let f = decode_function("poll", bytes, 0x400000, 0x400000 + bytes.len() as u64).unwrap();
    let mut c = emit_chunks(&[f], &EmitOptions::default())
        .unwrap()
        .remove(0)
        .c;
    c.push_str(
        r#"
void lx_dispatch(Cpu*c){
  puts("POLL");fflush(stdout);f_400000(c);
}
"#,
    );
    c
}

#[test]
fn main_in_a_clock_loop_observes_window_close_without_an_import() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let label = "runner-poll";
    let name = format!("Local\\psxrs-{label}-{}", std::process::id());
    let slots = Arc::new(Slots::create(&name).unwrap());
    let source = super::super::source(&super::super::manifest(&[]), 0x40_0000).unwrap();
    let graphics = graphics::create(None);
    let registry = Arc::new(os::Registry::default());
    graphics.stop_image_on_close(&registry, &slots);
    // rdtsc; test rsp,rsp; jne start; ret. The guest stack stays live.
    let code = guest(&[0x0f, 0x31, 0x48, 0x85, 0xe4, 0x75, 0xf9, 0xc3]);
    let mut runner = Runner::start_source(label, &source, &code, &[(words::ENV, &name)]);
    assert_eq!(runner.line(), "POLL");
    assert!(
        runner
            .lines
            .recv_timeout(Duration::from_millis(50))
            .is_err()
    );
    graphics.close_window().unwrap();
    assert!(registry.lifecycle_stopped());
    let done = runner.lines.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(done.starts_with("DONE 1 0 0 0 0 0 "), "{done}");
    assert_eq!(runner.exit_code(), Some(1));
    assert!(!slots.stopped());
}

#[test]
fn a_finite_clock_loop_returns_normally_with_a_live_registry() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let label = "runner-clock";
    let name = format!("Local\\psxrs-{label}-{}", std::process::id());
    let slots = Slots::create(&name).unwrap();
    let source = super::super::source(&super::super::manifest(&[]), 0x40_0000).unwrap();
    // mov ecx,256; pause; rdtsc; dec ecx; jne pause; ret
    let code = guest(&[
        0xb9, 0, 1, 0, 0, 0xf3, 0x90, 0x0f, 0x31, 0xff, 0xc9, 0x75, 0xf8, 0xc3,
    ]);
    let mut runner = Runner::start_source(label, &source, &code, &[(words::ENV, &name)]);
    assert_eq!(runner.line(), "POLL");
    assert!(runner.line().starts_with("DONE 0 "));
    assert_eq!(runner.exit_code(), Some(0));
    assert!(!slots.stopped());
}
