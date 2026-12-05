//! The launcher's data and the rules over it, with no I/O: games, the library, statuses, filters,
//! psxrs-build's arguments and answers, the library file's JSON.
pub mod args;
pub mod build_layout;
pub mod card_state;
pub mod dates;
pub mod doctor;
pub mod facts;
pub mod fill;
pub mod filter;
pub mod game;
pub mod game_json;
pub mod json_fields;
pub mod library;
pub mod library_json;
pub mod names;
pub mod output_lines;
pub mod path_text;
pub mod qtjson;

#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod model_tests;
