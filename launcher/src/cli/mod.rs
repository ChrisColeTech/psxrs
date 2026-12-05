//! The command line. A verb that needs no window (`--build`, `--relink`, `--smoke-build`,
//! `--source`, `--doctor`, `--check-image`) runs headless; everything else opens the window.
mod flags;
mod headless;
pub mod options;
mod startup;
mod window;

pub use options::{Options, parse_from};

use crate::flows::App;
use crate::services::data_dir;

/// Runs the launcher as the options say; its exit code.
pub fn run(o: Options) -> i32 {
    let note = crate::services::startup_log::note;
    if o.library.is_none() {
        note(&format!("data folder {}", data_dir::data_dir()));
    }
    if let Some(image) = &o.check_image {
        return headless::check_image(image);
    }
    let path = o.library.clone().unwrap_or_else(data_dir::library_path);
    if o.smoke_build.is_some() && (o.build_output.is_none() || o.library.is_none()) {
        return 2;
    }
    if o.headless() {
        let mut app = App::new(&path, o.demo, crate::services::jobs::noop());
        app.interactive = false;
        app.open();
        return headless::run(&mut app, &o);
    }
    window::run(&path, &o)
}
