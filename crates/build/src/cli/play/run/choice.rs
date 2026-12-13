//! A choice surface belongs to one runtime worker, including its unwind path.
use super::RunHost;
use front::model::host::ChoicePrompt;
use std::sync::Arc;

pub(super) struct Withdraw(pub Arc<os::PadInput>);

impl Drop for Withdraw {
    fn drop(&mut self) {
        self.0.close_save_choices();
    }
}

impl RunHost {
    pub(super) fn enable_save(&self) -> bool {
        let Some(test) = &self.test else { return false };
        let root = test
            .folder()
            .join(crate::cli::lift_run::families::SAVE_FOLDER[1]);
        self.graphics.is_none()
            && test.check(&root).is_ok()
            && root
                .symlink_metadata()
                .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
            && self.route.pad().enable_save_choices()
    }

    pub(super) fn prompt(&self) -> Option<ChoicePrompt> {
        let (generation, can_cancel) = self.route.pad().save_choice()?;
        Some(ChoicePrompt {
            generation,
            title: "Save Game".into(),
            rows: vec!["New Save".into()],
            can_cancel,
        })
    }
}

#[cfg(test)]
#[path = "tests/choice.rs"]
mod tests;
