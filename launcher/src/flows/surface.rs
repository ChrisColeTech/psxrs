//! The surfaces that open over the main window: the dialogs (each a modal child window), the message and
//! question boxes, the engine badge's popup.

use super::Action;
use super::properties::PropertiesDraft;
use super::settings::SettingsDraft;

/// A question's tick box: its words, its explanation (the info mark), whether it is ticked, and what Yes
/// asks for while it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub label: String,
    pub tip: String,
    pub on: bool,
    pub yes_on: Action,
}

/// A question's words: the window's title, the heading (the question itself), the text under it
/// (may be empty) and the verb of its one button ("Remove"); the X and Escape answer No.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub title: String,
    pub heading: String,
    pub text: String,
    pub verb: String,
}

impl Ask {
    pub fn new(title: &str, heading: &str, text: &str, verb: &str) -> Self {
        let own = |s: &str| s.to_string();
        Self {
            title: own(title),
            heading: own(heading),
            text: own(text),
            verb: own(verb),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Surface {
    /// A message box: `context` titles the window (the task or place it belongs to: "Add game",
    /// "Build"), `title` is its heading (the message itself: "Cannot add game").
    Message {
        context: String,
        title: String,
        text: String,
        error: bool,
        /// the message's own verbs: (label, web address) ghost buttons at the footer's leading side
        links: Vec<(String, String)>,
    },
    Question {
        ask: Ask,
        yes: Action,
        no: Option<Action>,
        default_no: bool,
        check: Option<Check>,
    },
    Properties(Box<PropertiesDraft>),
    Settings(Box<SettingsDraft>),
    ToolPopup,
}

impl Surface {
    /// The child window's key (one native window per key).
    pub fn key(&self, at: usize) -> String {
        match self {
            Surface::Message { .. } | Surface::Question { .. } => format!("message-{at}"),
            Surface::Properties(p) if p.adding => "add-game".into(),
            Surface::Properties(_) => "properties".into(),
            Surface::Settings(_) => "settings".into(),
            Surface::ToolPopup => "tool-popup".into(),
        }
    }
}
