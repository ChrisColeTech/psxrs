//! Window-thread ownership of an optional, nonblocking host prompt.
mod capture;
mod card;
mod input;
mod popup;
mod window_class;

use super::{closing, message_loop::State, presses};
use crate::constants::choice as words;
use crate::model::host::ChoicePrompt;
use popup::Popup;
use windows_sys::Win32::Foundation::HWND;

pub(super) use capture::compose;
pub(super) use input::{Source, button, finish_pad, key};

#[derive(Default)]
pub(super) struct Choice {
    popup: Option<Popup>,
    enabled: bool,
    prompt: Option<ChoicePrompt>,
    row: usize,
    visible: bool,
    armed: bool,
    draining: bool,
    pub input: input::Holds,
}

impl Choice {
    fn matches(&self, current: Option<ChoicePrompt>) -> bool {
        self.visible && self.pending() && self.prompt == current
    }

    pub fn pending(&self) -> bool {
        self.prompt.is_some()
    }

    pub fn active(&self) -> bool {
        self.pending() || self.draining
    }

    pub fn hide(&mut self) {
        self.armed = false;
        self.visible = false;
        if let Some(popup) = &mut self.popup {
            popup.hide();
        }
    }

    pub fn status(&self) -> String {
        let Some(prompt) = &self.prompt else {
            return "choice_visible 0\n".to_owned();
        };
        format!(
            "choice_visible {}\nchoice_generation {}\nchoice_armed {}\n\
             choice_rows {}\nchoice_row {}\nchoice_can_cancel {}\n",
            u8::from(self.visible),
            prompt.generation,
            u8::from(self.armed),
            prompt.rows.len(),
            self.row,
            u8::from(prompt.can_cancel)
        )
    }
}

pub(super) fn install(hwnd: HWND, state: &mut State<'_>) {
    if let Some(popup) = Popup::create(hwnd)
        && state.host.enable_choices()
    {
        state.choice.enabled = true;
        state.choice.popup = Some(popup);
    }
}

/// Check again between queued commands. A newly observed generation is never armed here.
pub(super) fn poll(state: &mut State<'_>) {
    if !state.choice.enabled || state.close_started.is_some() {
        return;
    }
    let next = state.host.choice_prompt();
    if state.choice.prompt == next {
        if state.choice.visible
            && let Some(popup) = &state.choice.popup
            && !popup.ready()
        {
            failed(state);
        }
        return;
    }
    state.choice.hide();
    state.choice.row = 0;
    state.choice.draining = next.is_none();
    state.choice.prompt = next;
    state.choice.input.shield();
    presses::neutral(state);
}

/// Run on the normal timer, after closing has first refusal. Never acquire the presenter.
pub(super) fn display(hwnd: HWND, state: &mut State<'_>) {
    poll(state);
    if state.help || state.close_started.is_some() {
        state.choice.hide();
        return;
    }
    let choice = &mut state.choice;
    let Some(prompt) = &choice.prompt else { return };
    let result = choice
        .popup
        .as_mut()
        .and_then(|popup| popup.display(hwnd, prompt, choice.row));
    match result {
        Some(true) => choice.visible = true,
        Some(false) => choice.hide(),
        None => failed(state),
    }
}

fn failed(state: &mut State<'_>) {
    state.session.logger.line(words::FAILED);
    state.error = Some(words::FAILED.to_owned());
    closing::request(state);
}

/// Only a painted generation, after a whole input drain and neutral edges, may be answered.
pub(super) fn settled(state: &mut State<'_>) {
    let choice = &mut state.choice;
    if !choice.input.released() || state.close_started.is_some() {
        return;
    }
    choice.armed = choice.visible && !state.help;
    if choice.draining {
        choice.draining = false;
        presses::shield(state, state.axes.sources.focused, state.help);
    }
}

#[cfg(test)]
#[path = "tests/choice.rs"]
mod tests;
