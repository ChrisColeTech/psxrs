//! The verbs that run without a window: they print their outcome and exit 0 or 1 (2 for refused
//! arguments).

use super::{Options, startup};
use crate::constants::timing;
use crate::flows::{App, Outcome};
use std::time::Duration;

/// Waits for the outcome the verb produces; its exit code.
fn outcome(app: &mut App) -> i32 {
    let (limit, start) = (
        Duration::from_secs(timing::HEADLESS_LIMIT_S),
        std::time::Instant::now(),
    );
    loop {
        if let Some(Outcome::Smoke(ok)) = app.outcomes.first().cloned() {
            return i32::from(!ok);
        }
        if !app.working() || start.elapsed() > limit {
            return 1;
        }
        app.wait_idle(Duration::from_millis(50));
    }
}

pub fn run(app: &mut App, o: &Options) -> i32 {
    app.refresh_tools_now();
    startup::apply(app, o);
    let source_changed = if let Some(source) = &o.source {
        match app.set_source(source) {
            Ok(path) => {
                println!("Source: {path}");
                true
            }
            Err(e) => {
                eprintln!("Source error: {e}");
                return 1;
            }
        }
    } else {
        false
    };
    if o.doctor {
        // the check above asked psxrs-build's doctor already
        println!("{}", app.doctor_text());
        return i32::from(!app.tools.doctor.as_ref().is_some_and(|d| d.ok()));
    }
    if let Some(input) = &o.smoke_build {
        let output = o.build_output.clone().unwrap_or_default();
        if !app.import_source(input, false, &output) {
            return 2;
        }
        app.start_build();
    } else if o.build {
        app.start_build();
    } else if o.relink {
        app.start_relink();
    } else if source_changed {
        return 0;
    }
    outcome(app)
}

/// `--check-image`: the decoder's answer; 0 when it decodes.
pub fn check_image(path: &str) -> i32 {
    match crate::flows::decode_artwork(path) {
        Ok(img) => {
            println!("Artwork decoded: {} x {}", img.width(), img.height());
            0
        }
        Err(e) => {
            eprintln!("Artwork decode failed: {e}");
            1
        }
    }
}
