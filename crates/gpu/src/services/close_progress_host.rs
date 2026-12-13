//! Observe close without acquiring anything to report it. Save errors still do not
//! replace the detach result, and existing messages retain their order.
use super::{AtomicU64, Error, Host, Presenter};
use crate::services::close_gate::{Progress, Stage};

impl Host {
    /// Optional cumulative close markers, independent of the renderer and presenter.
    pub fn close_window_observed(&self, bits: Option<&AtomicU64>) -> Result<(), Error> {
        let progress = Progress(bits);
        progress.mark(Stage::Report);
        self.close_report();
        progress.mark(Stage::Reported);
        let closed = self.presenter.close_observed(progress, Presenter::detach);
        progress.mark(Stage::GateReturned);
        progress.mark(Stage::CacheLock);
        if let Ok(presenter) = self.presenter.retained() {
            progress.mark(Stage::Saving);
            match presenter.context().save_pipeline_cache() {
                Ok(Some(line)) => {
                    progress.mark(Stage::Saved);
                    eprintln!("{line}");
                }
                Ok(None) => progress.mark(Stage::NoSave),
                Err(error) => {
                    progress.mark(Stage::SaveError);
                    eprintln!("pipeline cache not saved: {error}");
                }
            }
        } else {
            progress.mark(Stage::CacheLockError);
        }
        progress.mark(Stage::End);
        closed
    }
}
