use super::Graphics;

impl Graphics {
    /// Whether the title is a PS4's, known from its package before its first draw makes the
    /// device; a device made already keeps what it was made with.
    pub fn set_ps4(&self, ps4: bool) {
        self.ps4.store(ps4, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn set_fps_limit(&self, fps: u32) {
        self.pacing.set(fps);
    }

    pub fn cancel_host_wait(&self) {
        self.pacing.cancel();
    }

    pub fn available(&self) -> bool {
        self.host.get().is_some_and(Result::is_ok)
    }

    pub fn diagnostics(&self) -> String {
        match self.host.get() {
            None => "gpu_state not initialized\n".to_owned(),
            Some(Err(error)) => format!("gpu_state failed: {error}\n"),
            Some(Ok(host)) => {
                let (flips, submits, shown) = host.diagnostic_counts();
                format!(
                    "gpu_state initialized\ngame_flips {flips}\n\
                         gnm_submits {submits}\naccepted_presents {shown}\n"
                )
            }
        }
    }
}
