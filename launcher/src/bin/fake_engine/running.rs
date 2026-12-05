//! The fake engine's answer that runs until it is ended: `sleep` (a minute, for the cancel tests).

pub fn sleep() -> i32 {
    std::thread::sleep(std::time::Duration::from_secs(60));
    0
}
