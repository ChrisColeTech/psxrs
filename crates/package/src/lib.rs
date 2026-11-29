//! Containers and metadata for PlayStation 4 and PlayStation 5 sources: packages (`.pkg`), extracted game
//! folders, SELF executables, `param.sfo` and `param.json`. One console-neutral interface:
//! `probe(source) -> Game { console, title_id, title, version, icon, layout }`.
//!
//! Layer order inside this crate: `constants` (numbers and words), `model` (pure types),
//! `formats` (pure functions on byte slices), `services` (file and OS access). `formats` and `services`
//! arrive with the P1 slice; docs/01-PLAN.md holds the slice plan.

pub mod constants;
pub mod model;

pub use model::{Console, Error, Game, SourceKind};
