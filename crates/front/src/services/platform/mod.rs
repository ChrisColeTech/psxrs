#[cfg(windows)]
mod fullscreen;
#[cfg(windows)]
mod icon;
#[cfg(windows)]
mod message_loop;
#[cfg(windows)]
mod window;

#[cfg(windows)]
pub use window::run;

#[cfg(not(windows))]
pub fn run(
    _title: &str,
    _image: &super::icon::Image,
    _config: psxrs_config::Config,
    _host: &mut dyn crate::model::FrontHost,
) -> Result<psxrs_config::Config, String> {
    Err("the psxrs shell window requires Windows".to_string())
}
