use super::*;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn failure() -> Error {
    Error::Vulkan {
        operation: "injected render fence wait",
        code: -4,
    }
}

#[test]
fn unknown_render_completion_blocks_retirement_and_reuse() {
    let mut render = RenderUse::default();
    assert!(matches!(
        render.submit(|| Err::<(), _>(failure())),
        Err(Error::Vulkan { code: -4, .. })
    ));
    assert!(
        render.check().is_err(),
        "acquire/present fence retirement cannot clear render ownership"
    );
    assert!(
        render
            .submit::<()>(|| panic!("command resource reused"))
            .is_err()
    );
    // Retirement must test this before either release-image or semaphore destruction.
    let mut released = false;
    let retirement = render.check().map(|()| released = true);
    assert!(retirement.is_err());
    assert!(!released);
}

#[test]
fn only_positive_render_completion_permits_retirement() {
    let mut render = RenderUse::default();
    render.run(|| Ok(()));
    assert!(render.check().is_ok());
    render.before_drop();
}

struct Probe(&'static str);
impl Drop for Probe {
    fn drop(&mut self) {
        eprintln!("DROP {}", self.0);
    }
}

struct Owners {
    // Same dangerous order as Presenter: commands would otherwise be destroyed first.
    _commands: Probe,
    render: RenderUse,
    _semaphore: Probe,
    _image: Probe,
}
impl Drop for Owners {
    fn drop(&mut self) {
        self.render.before_drop();
    }
}

#[test]
fn injected_error_child() {
    let Ok(mode) = std::env::var("PSXRS_PRESENT_ERROR_CHILD") else {
        return;
    };
    let mut owners = Owners {
        _commands: Probe("commands"),
        render: RenderUse::default(),
        _semaphore: Probe("semaphore"),
        _image: Probe("acquired image"),
    };
    let _temporary_panel_image = Probe("temporary source image");
    eprintln!("owners live; injected CPU error; no Vulkan calls");
    if mode == "run" {
        owners.render.run(|| Err::<(), _>(failure()));
    } else {
        let _ = owners.render.submit(|| Err::<(), _>(failure()));
        drop(owners);
    }
    eprintln!("REUSE commands; RELEASE image; DESTROY semaphore");
}

#[test]
fn unknown_completion_fail_stops_before_any_owner_can_drop_or_reuse() {
    for mode in ["run", "drop"] {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "services::platform::present::render_use::tests::injected_error_child",
                "--nocapture",
            ])
            .env("PSXRS_PRESENT_ERROR_CHILD", mode)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while child.try_wait().unwrap().is_none() {
            if Instant::now() >= deadline {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("owned CPU fail-stop child exceeded five seconds");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let output = child.wait_with_output().unwrap();
        assert!(!output.status.success());
        let log = String::from_utf8_lossy(&output.stderr);
        assert!(log.contains("owners live"), "{log}");
        assert!(log.contains(words::RENDER_FATAL), "{log}");
        if mode == "run" {
            assert!(log.contains("injected render fence wait failed with VkResult -4"));
        }
        for forbidden in ["DROP", "REUSE", "RELEASE", "DESTROY"] {
            assert!(!log.contains(forbidden), "{log}");
        }
    }
}
