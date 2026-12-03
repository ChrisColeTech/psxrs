//! A failed Commands call (including its discarded idle-wait error) is no completion proof.
use crate::{constants::present as words, model::Error};

#[derive(Default)]
pub(super) struct RenderUse {
    unconfirmed: bool,
}

impl RenderUse {
    pub fn check(&self) -> Result<(), Error> {
        if self.unconfirmed {
            Err(Error::Driver(words::RENDER_UNCONFIRMED.into()))
        } else {
            Ok(())
        }
    }

    fn submit<T>(&mut self, submit: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
        self.check()?;
        self.unconfirmed = true;
        let result = submit();
        // Only positive fence completion (Commands success), never an error-time idle attempt.
        if result.is_ok() {
            self.unconfirmed = false;
        }
        result
    }

    /// Fail before returning to callers: even a temporary panel image must not unwind/drop.
    /// Commands cannot distinguish pre-submit failure here, so every error is conservative.
    pub fn run<T>(&mut self, submit: impl FnOnce() -> Result<T, Error>) -> T {
        match self.submit(submit) {
            Ok(value) => value,
            Err(error) => stop(&error),
        }
    }

    /// Backstop before *any* presenter field, including Commands, is destroyed.
    pub fn before_drop(&self) {
        if let Err(error) = self.check() {
            stop(&error);
        }
    }
}

fn stop(error: &Error) -> ! {
    eprintln!("{}: {error}", words::RENDER_FATAL);
    std::process::abort()
}

impl Drop for super::Presenter {
    fn drop(&mut self) {
        if let Some(generation) = self
            .swapchain
            .as_ref()
            .and_then(|chain| chain.generation.as_ref())
        {
            generation.render.before_drop();
        }
    }
}

#[cfg(test)]
#[path = "tests/render_use.rs"]
mod tests;
