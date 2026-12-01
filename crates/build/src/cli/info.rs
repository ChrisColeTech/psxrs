//! The `info` verb: probe a source and print console, title id, title, version and content id;
//! with `--icon <png>` also write its `icon0.png` there (the launcher's card, docs/03).

use std::path::Path;

use crate::constants::{out, words};

pub fn run(arguments: &[String]) -> i32 {
    let (source, icon) = match arguments {
        [source] => (source, None),
        [source, flag, icon] if flag == "--icon" => (source, Some(icon)),
        _ => {
            eprint!("{}", words::USAGE);
            return out::EXIT_BAD_ARGUMENTS;
        }
    };
    let game = match package::probe(Path::new(source)) {
        Ok(game) => game,
        Err(error) => {
            eprintln!("{}: {}", words::PROGRAM, error);
            return out::EXIT_FAILED;
        }
    };
    println!("{} {}", words::LABEL_CONSOLE, game.console);
    println!("{} {}", words::LABEL_TITLE_ID, game.title_id);
    println!("{} {}", words::LABEL_TITLE, game.title);
    println!("{} {}", words::LABEL_VERSION, game.version);
    println!("{} {}", words::LABEL_CONTENT_ID, game.content_id);
    let Some(icon) = icon else {
        return out::EXIT_OK;
    };
    if game.icon_png.is_empty() {
        eprintln!("{}: {source}: {}", words::PROGRAM, words::NO_ICON);
        return out::EXIT_FAILED;
    }
    if let Err(error) = std::fs::write(icon, &game.icon_png) {
        eprintln!("{}: {icon}: {error}", words::PROGRAM);
        return out::EXIT_FAILED;
    }
    println!("{} {icon}", words::LABEL_ICON);
    out::EXIT_OK
}
