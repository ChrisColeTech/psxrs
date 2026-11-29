//! Containers and metadata for PlayStation 4 and PlayStation 5 sources: packages (`.pkg`), extracted game
//! folders, SELF executables, `param.sfo` and `param.json`. One console-neutral interface:
//! `probe(source) -> Game { console, title_id, title, version, icon, layout }`.
//!
//! Layer order inside this crate: `constants` (numbers and words), `model` (pure types),
//! `crypto` (keysets and pure key derivations), `formats` (pure functions on byte slices),
//! `services` (file and OS access).

pub mod constants;
pub mod crypto;
pub mod formats;
pub mod model;
pub mod services;

pub use model::{Console, Error, ExecutableFile, ExecutableSource, Game, SourceKind};
pub use services::{open_executables, probe};
