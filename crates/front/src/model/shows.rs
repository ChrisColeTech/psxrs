/// What the window shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Shows {
    /// What the window paints on itself: the panel, or the help.
    #[default]
    Painted,
    /// The run's frames, which cover what is painted.
    Frames,
    /// The run has stopped, and its last frame still covers the panel.
    PanelWaiting,
    /// The run has stopped, and the panel is shown in place of its frames.
    Panel,
    /// The panel could not be shown over the last frame, and why. It is still painted.
    PanelFailed(String),
}

impl Shows {
    /// Whether the painted picture has to be handed to the host, which shows it.
    pub fn takes_panel(&self) -> bool {
        matches!(self, Self::PanelWaiting | Self::Panel)
    }

    /// `status`'s `window_shows`.
    pub fn text(&self) -> String {
        match self {
            Self::Painted => "panel".to_owned(),
            Self::Frames => "frames".to_owned(),
            Self::PanelWaiting => {
                "last_frame (the run has stopped; its panel is not shown yet)".to_owned()
            }
            Self::Panel => "panel (the run has stopped; captures give its last frame)".to_owned(),
            Self::PanelFailed(error) => {
                let error = error.replace(['\r', '\n'], " ");
                format!("last_frame (the stop panel failed, the log has the reason: {error})")
            }
        }
    }
}
