//! The command line: what the flags asked for.

use clap::ArgMatches;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Options {
    pub library: Option<String>,
    pub demo: bool,
    pub list_view: bool,
    pub show_console: bool,
    pub show_properties: bool,
    pub properties_tab: usize,
    pub show_filters: bool,
    pub preview_theme: Option<String>,
    pub preview_accent: Option<String>,
    pub select_title: Option<String>,
    pub source: Option<String>,
    pub check_image: Option<String>,
    pub show_appearance: bool,
    pub build: bool,
    pub relink: bool,
    pub psxrs_build: Option<String>,
    pub show_menu: Option<String>,
    pub screenshot: Option<String>,
    pub screenshot_delay: u64,
    pub record: Option<String>,
    pub show_engine_settings: bool,
    pub doctor: bool,
    pub smoke_build: Option<String>,
    pub build_output: Option<String>,
    pub show_window: Option<String>,
    pub show_add: Option<String>,
}

impl Options {
    /// A command that runs without a window and exits with its outcome.
    pub fn headless(&self) -> bool {
        self.screenshot.is_none()
            && (self.build
                || self.relink
                || self.smoke_build.is_some()
                || self.source.is_some()
                || self.doctor)
    }
}

pub use super::flags::command;

pub fn parse_from<I, T>(args: I) -> Result<Options, clap::Error>
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    let m = command().try_get_matches_from(args)?;
    Ok(from_matches(&m))
}

fn from_matches(m: &ArgMatches) -> Options {
    let s = |n: &str| m.get_one::<String>(n).cloned();
    let f = |n: &str| m.get_flag(n);
    Options {
        library: s("library"),
        demo: f("demo"),
        list_view: f("list-view"),
        show_console: f("show-console"),
        show_properties: f("show-properties"),
        properties_tab: s("properties-tab")
            .and_then(|t| t.parse().ok())
            .unwrap_or(0),
        show_filters: f("show-filters"),
        preview_theme: s("preview-theme"),
        preview_accent: s("preview-accent"),
        select_title: s("select-title"),
        source: s("source"),
        check_image: s("check-image"),
        show_appearance: f("show-appearance"),
        build: f("build"),
        relink: f("relink"),
        psxrs_build: s("psxrs-build"),
        show_menu: s("show-menu"),
        screenshot: s("screenshot"),
        screenshot_delay: s("screenshot-delay")
            .and_then(|t| t.parse().ok())
            .unwrap_or(1100),
        record: s("record"),
        show_engine_settings: f("show-engine-settings"),
        doctor: f("doctor"),
        smoke_build: s("smoke-build"),
        build_output: s("build-output"),
        show_window: s("show-window"),
        show_add: s("show-add"),
    }
}

#[cfg(test)]
#[path = "options_tests.rs"]
mod tests;
