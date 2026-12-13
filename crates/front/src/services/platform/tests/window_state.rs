use std::{
    cell::RefCell,
    collections::HashSet,
    rc::Rc,
    sync::{Arc, atomic::Ordering, mpsc},
};

use super::Restore;
use crate::model::host::ChoicePrompt;
use crate::model::{FrontHost, Key, Status};
use crate::services::platform::{
    help_window, input_events, message_loop::State, presses, sizing, title::Title,
};
use crate::services::{icon::Image, log::Logger, metrics::Metrics, session::Session};

#[derive(Default)]
pub(crate) struct Seen {
    focused: bool,
    pub axes: input::Axes,
    pub buttons: HashSet<input::Button>,
    pub prompt: Option<ChoicePrompt>,
    pub answers: Vec<(u64, Option<usize>)>,
    pub reject: bool,
    pub quits: usize,
    pub touches: usize,
    pub motions: usize,
    pub downs: usize,
}
struct Host(Rc<RefCell<Seen>>);
impl FrontHost for Host {
    fn choice_prompt(&self) -> Option<ChoicePrompt> {
        self.0.borrow().prompt.clone()
    }
    fn answer_choice(&mut self, generation: u64, row: Option<usize>) -> bool {
        let mut seen = self.0.borrow_mut();
        seen.answers.push((generation, row));
        if seen.reject || seen.prompt.as_ref().map(|p| p.generation) != Some(generation) {
            return false;
        }
        seen.prompt = None;
        true
    }
    fn focus_changed(&mut self, focused: bool) {
        self.0.borrow_mut().focused = focused;
    }
    fn key_down(&mut self, _: Key) {}
    fn button_changed(&mut self, _: &str, button: input::Button, down: bool) {
        if down {
            self.0.borrow_mut().downs += 1;
            self.0.borrow_mut().buttons.insert(button);
        } else {
            self.0.borrow_mut().buttons.remove(&button);
        }
    }
    fn axes_changed(&mut self, _: &str, axes: input::Axes) {
        self.0.borrow_mut().axes = axes;
    }
    fn motion_changed(&mut self, _: &str, _: input::Motion) {
        self.0.borrow_mut().motions += 1;
    }
    fn touch_changed(&mut self, _: u32, _: u32, pressed: bool) {
        self.0.borrow_mut().touches += usize::from(pressed);
    }
    fn quit_requested(&mut self) {
        self.0.borrow_mut().quits += 1;
    }
}

pub(crate) fn with_state(name: &str, test: impl FnOnce(&mut State<'_>, &Rc<RefCell<Seen>>)) {
    let root = std::env::temp_dir().join(format!("front-state-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&root).expect("fixture directory");
    let (input_sender, input) = mpsc::channel();
    let mut session = Session {
        logger: Logger::open(&root.join("run.log")).expect("log"),
        status: Arc::new(Status::new((1280, 720), false, "fixture")),
        commands: mpsc::channel().1,
        input,
        monitor: input::Monitor::start_with(input_sender, false, || panic!("no pad access")),
        metrics: Metrics::start(&root, "fixture").expect("metrics"),
        run_dir: root.clone(),
        config_path: root.join("psxrs.ini"),
        test: None,
    };
    let seen = Rc::new(RefCell::new(Seen::default()));
    let mut host = Host(seen.clone());
    let image = Image {
        width: 1,
        height: 1,
        bgra: vec![255; 4],
    };
    let mut state = State {
        host: &mut host,
        session: &mut session,
        image: &image,
        details: String::new(),
        run_state: None,
        config: config::Config::default(),
        restore: None,
        resizing: false,
        error: None,
        help: false,
        help_window: std::ptr::null_mut(),
        feedback: String::new(),
        cap_effective: None,
        last_metrics: 0.0,
        title: Title::new("fixture"),
        shows: Default::default(),
        axes: Default::default(),
        choice: Default::default(),
        close_started: None,
    };
    test(&mut state, &seen);
    drop(state);
    drop(session);
    std::fs::remove_dir_all(root).expect("cleanup");
}

fn restore(style: isize) -> Restore {
    Restore {
        style,
        // SAFETY: inert test placement, never passed to Win32; only ownership is exercised.
        placement: unsafe { std::mem::zeroed() },
    }
}

#[test]
fn initial_and_help_restoration_publish_the_actual_state_and_keep_the_restore_token() {
    with_state("fullscreen", |state, _| {
        sizing::initial_with(state, || panic!("windowed preference must not enter"));
        state.config.fullscreen = true;
        sizing::initial_with(state, || Ok(restore(17)));
        assert!(state.restore.is_some() && state.config.fullscreen);
        assert!(state.session.status.fullscreen.load(Ordering::Acquire));
        assert!(!state.resizing);
        sizing::initial_with(state, || {
            panic!("already fullscreen must not replace placement")
        });
        assert_eq!(state.restore.as_ref().expect("original token").style, 17);

        // Help temporarily left fullscreen but kept the preference. The old path kept status0.
        state.restore = None;
        state
            .session
            .status
            .fullscreen
            .store(false, Ordering::Release);
        sizing::initial_with(state, || Ok(restore(23)));
        assert_eq!(state.restore.as_ref().expect("restored token").style, 23);
        assert!(state.session.status.fullscreen.load(Ordering::Acquire));
        assert!(state.config.fullscreen && state.error.is_none());
    });
}

#[test]
fn failed_initial_or_help_restore_cannot_publish_the_requested_fullscreen_state() {
    with_state("failed-fullscreen", |state, _| {
        for initial_status in [true, false] {
            state.config.fullscreen = true;
            state
                .session
                .status
                .fullscreen
                .store(initial_status, Ordering::Release);
            sizing::initial_with(state, || Err("injected enter failure".to_owned()));
            assert!(!state.config.fullscreen && state.restore.is_none() && !state.resizing);
            assert!(!state.session.status.fullscreen.load(Ordering::Acquire));
            assert_eq!(
                state.error.take().as_deref(),
                Some("injected enter failure")
            );
        }
        // The explicit-toggle route also sees a real native failure (invalid HWND, no window).
        sizing::toggle(std::ptr::null_mut(), state);
        assert!(state.error.is_some() && state.restore.is_none());
        assert!(
            !state.config.fullscreen && !state.session.status.fullscreen.load(Ordering::Acquire)
        );
    });
}

#[test]
fn modal_close_reconciles_focus_and_delivers_keys_without_a_duplicate_focus_reset() {
    with_state("focus", |state, seen| {
        input_events::focus(state, true);
        presses::keyboard(state, b'W' as u32, true);
        assert_eq!(seen.borrow().axes.left.1, 0);
        state.help = true;
        input_events::focus(state, false);
        assert_eq!(seen.borrow().axes.left.1, 128);
        assert!(state.axes.sources.modal);

        // Reproduce grant5's status/source disagreement before dismissal.
        state.session.status.focused.store(true, Ordering::Release);
        help_window::prepare_close(state);
        input_events::reconcile_with(state, || true);
        assert!(state.session.status.focused.load(Ordering::Acquire));
        assert!(state.axes.sources.focused && !state.axes.sources.modal && seen.borrow().focused);
        presses::keyboard(state, b'W' as u32, true);
        presses::keyboard(state, b'X' as u32, true);
        assert_eq!(seen.borrow().axes.left.1, 0);
        assert!(seen.borrow().buttons.contains(&input::Button::Cross));
        // A queued focus notification after explicit reconciliation must not release new keys.
        input_events::reconcile_with(state, || true);
        assert_eq!(seen.borrow().axes.left.1, 0);
        assert!(seen.borrow().buttons.contains(&input::Button::Cross));

        state.help = true;
        help_window::prepare_close(state);
        input_events::reconcile_with(state, || false); // native activation denied
        presses::keyboard(state, b'X' as u32, true);
        assert!(
            !state.axes.sources.focused && !state.session.status.focused.load(Ordering::Acquire)
        );
        assert!(!seen.borrow().focused && seen.borrow().buttons.is_empty());
        assert_eq!(seen.borrow().axes, input::Axes::default());
    });
}
