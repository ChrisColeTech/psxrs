use super::{ChoicePrompt, State, display, poll, settled};
use crate::model::control::Command;
use crate::services::control;
use crate::services::platform::{commands, fullscreen::tests::with_state, input_events, presses};
use input::{Axes, Button};
use std::ptr::null_mut;

fn prompt(generation: u64) -> ChoicePrompt {
    ChoicePrompt {
        generation,
        title: "Choose".into(),
        rows: vec!["First".into(), "Second".into()],
        can_cancel: true,
    }
}

fn send(state: &mut State<'_>, line: &str) -> String {
    poll(state);
    commands::command(null_mut(), state, control::parse(line).unwrap())
}

fn painted(state: &mut State<'_>) {
    state.choice.visible = true;
    settled(state);
}

#[test]
fn control_opener_and_dismissal_stay_neutral_until_every_release() {
    with_state("choice-control", |state, seen| {
        state.choice.enabled = true;
        send(state, "press Cross+LUp");
        assert!(seen.borrow().buttons.contains(&Button::Cross));
        assert_eq!(seen.borrow().axes.left.1, 0);
        seen.borrow_mut().prompt = Some(prompt(1));
        poll(state);
        assert!(seen.borrow().buttons.is_empty());
        assert_eq!(seen.borrow().axes, Axes::default());
        painted(state);
        assert!(!state.choice.armed);
        send(state, "press Cross");
        send(state, "key x");
        send(state, "release Cross+LUp");
        settled(state);
        assert!(!state.choice.armed);
        send(state, "unkey x");
        settled(state);
        assert!(state.choice.armed);
        assert!(seen.borrow().answers.is_empty());
        assert!(send(state, "press Cross").starts_with("pressed"));
        assert_eq!(seen.borrow().answers, [(1, Some(0))]);
        settled(state);
        assert!(state.axes.sources.modal);
        send(state, "press Cross");
        send(state, "press LUp");
        assert_eq!(seen.borrow().downs, 1);
        send(state, "release Cross");
        settled(state);
        assert!(!state.axes.sources.modal);
        assert_eq!(seen.borrow().axes, Axes::default());
        send(state, "press Circle");
        assert!(seen.borrow().buttons.contains(&Button::Circle));
    });
}

#[test]
fn focus_and_keyboard_aliases_cannot_repeat_or_confirm_an_unpainted_row() {
    with_state("choice-key", |state, seen| {
        state.choice.enabled = true;
        input_events::focus(state, true);
        presses::keyboard(state, 0x58, true);
        presses::keyboard(state, 0x20, true);
        seen.borrow_mut().prompt = Some(prompt(2));
        poll(state);
        painted(state);
        presses::keyboard(state, 0x58, false);
        settled(state);
        assert!(!state.choice.armed);
        presses::keyboard(state, 0x20, false);
        settled(state);
        presses::keyboard(state, 0x28, true);
        presses::keyboard(state, 0x28, true);
        presses::keyboard(state, 0x28, false);
        settled(state);
        assert!(!state.choice.visible);
        presses::keyboard(state, 0x58, true);
        input_events::focus(state, false);
        painted(state);
        presses::keyboard(state, 0x58, true);
        assert!(seen.borrow().answers.is_empty());
        input_events::focus(state, true);
        assert!(state.axes.sources.modal);
        presses::keyboard(state, 0x58, true);
        presses::keyboard(state, 0x58, true);
        assert_eq!(seen.borrow().answers, [(2, Some(1))]);
        presses::keyboard(state, 0x58, false);
        settled(state);
        assert!(seen.borrow().buttons.is_empty());
    });
}

#[test]
fn pads_disconnect_without_replaying_sticks_or_answering_from_background() {
    with_state("choice-pad", |state, seen| {
        state.choice.enabled = true;
        input_events::focus(state, true);
        let held = Axes {
            left: (255, 128),
            ..Axes::default()
        };
        presses::real_axes(state, "a", held);
        presses::button(state, "b", Button::Cross, true);
        seen.borrow_mut().prompt = Some(prompt(3));
        poll(state);
        painted(state);
        presses::button(state, "a", Button::Circle, true);
        presses::disconnect(state, "b");
        presses::button(state, "a", Button::Circle, false);
        settled(state);
        input_events::focus(state, false);
        presses::button(state, "a", Button::Circle, true);
        presses::button(state, "a", Button::Circle, false);
        assert!(seen.borrow().answers.is_empty());
        input_events::focus(state, true);
        presses::button(state, "a", Button::Cross, true);
        presses::button(state, "a", Button::Circle, true);
        super::finish_pad(state);
        presses::button(state, "a", Button::Cross, false);
        presses::button(state, "a", Button::Circle, false);
        assert!(seen.borrow().answers.is_empty());
        presses::button(state, "a", Button::Circle, true);
        super::finish_pad(state);
        presses::button(state, "a", Button::Circle, false);
        settled(state);
        assert_eq!(seen.borrow().answers, [(3, None)]);
        presses::real_axes(state, "a", held);
        assert_eq!(seen.borrow().axes, Axes::default());
        presses::real_axes(state, "a", Axes::default());
        presses::real_axes(state, "a", held);
        assert_eq!(seen.borrow().axes, held);
    });
}

#[test]
fn a_queued_pad_press_cannot_answer_a_replacement_or_a_hidden_prompt() {
    with_state("choice-batch", |state, seen| {
        state.choice.enabled = true;
        input_events::focus(state, true);
        seen.borrow_mut().prompt = Some(prompt(7));
        poll(state);
        painted(state);
        presses::button(state, "a", Button::Cross, true);
        seen.borrow_mut().prompt = Some(prompt(8));
        super::finish_pad(state);
        presses::button(state, "a", Button::Cross, false);
        settled(state);
        assert!(!state.choice.visible);
        assert!(seen.borrow().answers.is_empty());
        painted(state);
        presses::button(state, "a", Button::Cross, true);
        state.choice.hide();
        super::finish_pad(state);
        assert!(seen.borrow().answers.is_empty());
        presses::button(state, "a", Button::Cross, false);
        painted(state);
        presses::button(state, "a", Button::Cross, true);
        super::finish_pad(state);
        assert_eq!(seen.borrow().answers, [(8, Some(0))]);
    });
}

#[test]
fn reject_chords_forbidden_back_and_stale_generations_then_quit_once() {
    with_state("choice-reject", |state, seen| {
        let mut first = prompt(4);
        first.can_cancel = false;
        seen.borrow_mut().prompt = Some(first);
        poll(state);
        assert!(!state.choice.active(), "no registered consumer");
        state.choice.enabled = true;
        poll(state);
        painted(state);
        send(state, "press Cross+Circle");
        send(state, "release Cross+Circle");
        send(state, "press Circle");
        send(state, "release Circle");
        send(state, "touch 1 1");
        commands::command(null_mut(), state, Command::Motion(input::Motion::default()));
        assert_eq!(seen.borrow().touches, 0);
        assert_eq!(seen.borrow().motions, 0);
        seen.borrow_mut().prompt = Some(prompt(5));
        send(state, "press Cross");
        send(state, "release Cross");
        assert!(seen.borrow().answers.is_empty());
        painted(state);
        seen.borrow_mut().reject = true;
        send(state, "key z");
        assert_eq!(seen.borrow().answers, [(5, None)]);
        assert!(state.choice.active());
        assert!(state.choice.status().contains("choice_generation 5\n"));
        assert_eq!(send(state, "quit"), "quitting\n");
        send(state, "quit");
        send(state, "press Cross");
        assert_eq!(seen.borrow().answers.len(), 1);
        assert_eq!(seen.borrow().quits, 1);
        assert!(!state.choice.visible);
    });
}

#[test]
fn missing_surface_closes_without_submitting() {
    with_state("choice-fail", |state, seen| {
        state.choice.enabled = true;
        seen.borrow_mut().prompt = Some(prompt(6));
        display(null_mut(), state);
        assert!(state.error.is_some());
        assert!(state.close_started.is_some());
        assert_eq!(seen.borrow().quits, 1);
        assert!(seen.borrow().answers.is_empty());
    });
}
