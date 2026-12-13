//! The AppKit shell window: creates the application and window through the adapter, hands the
//! content view's CAMetalLayer across to the host (`window_ready`), and runs the event pump
//! until the host accepts a close request (docs/13 §4.4).

use super::adapter::{self, Window};
use super::{message_loop, sizing};
use crate::model::FrontHost;

pub fn run(
    shown: &super::Shown<'_>,
    config: config::Config,
    host: &mut dyn FrontHost,
    session: &mut crate::services::session::Session,
) -> Result<config::Config, String> {
    let app = adapter::App::init()?;
    let window = Window::create(
        &app,
        shown.title,
        f64::from(config.width),
        f64::from(config.height),
    )?;
    window.set_details(shown.details)?;
    super::icon::set(&window, shown.image)?;
    window.show()?;
    let enabled = session.test.is_some() && window.prepare_choice() && host.enable_choices();
    let mut state = message_loop::State {
        choice: message_loop::choice::Choice::new(enabled),
        host,
        session,
        run_state: None,
        config,
        restore: None,
        resizing: false,
        error: None,
        feedback: String::new(),
        cap_effective: None,
        last_metrics: 0.0,
        title: super::title::Title::new(shown.title),
        shows: Default::default(),
        close_started: None,
        scripted: Default::default(),
        keyboard: Default::default(),
        keyboard_sent: Default::default(),
    };
    state.host.window_ready(window.layer());
    match state.host.set_fps_limit(state.config.fps_limit) {
        Ok(()) => state.cap_effective = Some(state.config.fps_limit),
        Err(error) => state.session.logger.line(&error),
    }
    sizing::initial_fullscreen(&window, &mut state);
    let result = message_loop::run(&window, &mut state);
    window.close();
    result?;
    Ok(state.config)
}
