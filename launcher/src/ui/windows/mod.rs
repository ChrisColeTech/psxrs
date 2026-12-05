//! The dialogs: each open surface is shown in its modal child window every frame; a window whose
//! surface closed is shut. Only the top surface takes input (a message over Properties, say).
mod message;
mod properties;
mod properties_tabs;
mod rail_window;
mod settings;
mod settings_tabs;

use crate::flows::surface::Surface;
use crate::flows::{Action, App};
use crate::ui::popups::child_window::{self, ChildSpec};
use egui::{Context, Id};

const OPEN_KEYS: &str = "psxrs-open-windows";

/// What a surface's body asks of the host.
#[derive(Default)]
pub struct Reply {
    /// the surface is done (accepted, cancelled, dismissed)
    pub close: bool,
    pub actions: Vec<Action>,
}

/// The spec of a surface's window.
fn spec<'a>(surface: &Surface, key: &'a str, title: &'a str) -> ChildSpec<'a> {
    use crate::constants::child_window as c;
    match surface {
        Surface::Properties(p) if p.adding => ChildSpec::surface(key, title, c::ADD_GAME),
        Surface::Properties(_) => ChildSpec::surface(key, title, c::PROPERTIES),
        Surface::Settings(_) => ChildSpec::surface(key, title, c::SETTINGS),
        Surface::Message {
            context,
            title: h,
            text,
            ..
        } => message::spec((key, title), (heading(context, h), text), false),
        Surface::Question { ask, check, .. } => {
            let words = (ask.heading.as_str(), ask.text.as_str());
            message::spec((key, title), words, check.is_some())
        }
        Surface::ToolPopup => ChildSpec::work(key, title, 0.0, 0.0),
    }
}

/// Shows every open dialog; returns the actions their answers ask for.
pub fn show(ctx: &Context, app: &mut App) -> Vec<Action> {
    let mut surfaces = std::mem::take(&mut app.surfaces);
    let count = surfaces.len();
    let mut kept = Vec::new();
    let mut actions = Vec::new();
    let mut open_keys: Vec<String> = Vec::new();
    for (at, mut surface) in surfaces.drain(..).enumerate() {
        if matches!(surface, Surface::ToolPopup) {
            kept.push(surface);
            continue;
        }
        let key = surface.key(at);
        let title = title_of(&surface);
        let top = at + 1 == count;
        let mut reply = Reply::default();
        let dismissed = child_window::show(ctx, &spec(&surface, &key, &title), |ui| {
            if !top {
                ui.disable();
            }
            reply = body(ui, app, &mut surface);
        });
        if dismissed {
            reply.close = true;
            reply.actions.extend(dismissal(app, &surface));
        }
        actions.append(&mut reply.actions);
        if reply.close {
            child_window::shut(ctx, &key);
        } else {
            open_keys.push(key);
            kept.push(surface);
        }
    }
    shut_gone(ctx, &open_keys);
    kept.append(&mut app.surfaces);
    app.surfaces = kept;
    actions
}

/// Windows open last frame but not now are shut (their next showing is a new opening).
fn shut_gone(ctx: &Context, open: &[String]) {
    let before: Vec<String> = ctx
        .data(|d| d.get_temp(Id::unique(OPEN_KEYS)))
        .unwrap_or_default();
    for key in before.iter().filter(|k| !open.contains(k)) {
        child_window::shut(ctx, key);
    }
    ctx.data_mut(|d| d.insert_temp(Id::unique(OPEN_KEYS), open.to_vec()));
}

fn title_of(surface: &Surface) -> String {
    use crate::constants::words_settings as s;
    match surface {
        // a message's window names its task; without one, the message's own short title
        Surface::Message { context, title, .. } => {
            if context.is_empty() {
                title.clone()
            } else {
                context.clone()
            }
        }
        Surface::Question { ask, .. } => ask.title.clone(),
        Surface::Properties(p) if p.adding => s::ADD_TITLE.into(),
        Surface::Properties(p) => format!("{}{}", p.game.title, s::PROPERTIES_TITLE),
        Surface::Settings(_) => s::SETTINGS_TITLE.into(),
        Surface::ToolPopup => String::new(),
    }
}

fn body(ui: &mut egui::Ui, app: &mut App, surface: &mut Surface) -> Reply {
    match surface {
        Surface::Message {
            context,
            title,
            text,
            error,
            links,
        } => message::message(ui, heading(context, title), text, (*error, links)),
        Surface::Question {
            ask,
            yes,
            no,
            default_no,
            check,
        } => message::question(ui, ask, (yes, no.as_ref()), *default_no, check.as_mut()),
        Surface::Properties(p) => properties::show(ui, app, p),
        Surface::Settings(s) => settings::show(ui, app, s),
        Surface::ToolPopup => Reply::default(),
    }
}

/// A message's heading: its title; its context when it has none.
fn heading<'a>(context: &'a str, title: &'a str) -> &'a str {
    if title.is_empty() { context } else { title }
}

/// The X, Escape or the OS closing a window: a Draft is discarded; a question is answered No.
fn dismissal(app: &mut App, surface: &Surface) -> Vec<Action> {
    match surface {
        Surface::Settings(_) => {
            app.cancel_settings();
            Vec::new()
        }
        Surface::Question { no: Some(no), .. } => vec![no.clone()],
        _ => Vec::new(),
    }
}
