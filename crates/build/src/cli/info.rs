//! The `info` verb: probe a source and print console, title id, title, version and content id.

use std::path::Path;

use psxrs_package::services::Opened;

use crate::constants::{out, words};

pub fn run(source: &str) -> i32 {
    let opened = match Opened::open(Path::new(source)) {
        Ok(opened) => opened,
        Err(error) => {
            eprintln!("{}: {}", words::PROGRAM, error);
            return out::EXIT_FAILED;
        }
    };
    let game = opened.game();
    println!("{} {}", words::LABEL_CONSOLE, game.console);
    println!("{} {}", words::LABEL_TITLE_ID, game.title_id);
    println!("{} {}", words::LABEL_TITLE, game.title);
    println!("{} {}", words::LABEL_VERSION, game.version);
    println!("{} {}", words::LABEL_CONTENT_ID, game.content_id);
    out::EXIT_OK
}
