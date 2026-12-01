//! The files PS5 shaders are stored in. A program's code ends where its footer says, and the
//! footer is tied to its shader object by offset, hash and size.

mod effect;
mod elf;
mod executable;
mod footer;
mod object;
mod view;

pub(crate) use effect::read_effect;
pub(crate) use elf::read_elf;
pub(crate) use executable::find_programs;
