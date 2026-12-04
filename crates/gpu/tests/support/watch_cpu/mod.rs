#[path = "../../../src/services/gfx10/checked.rs"]
mod checked;
#[path = "../../../src/services/gfx10_textures.rs"]
pub mod gfx10_textures;
#[path = "../../../src/services/gfx10_times.rs"]
pub mod gfx10_times;
#[path = "../../../src/services/kept.rs"]
pub mod kept;
#[path = "../../../src/services/watch_check.rs"]
pub mod watch_check;
#[path = "../../../src/services/watch_many.rs"]
pub mod watch_many;
pub mod gfx10 {
    pub(crate) use super::checked::Checked;
}
pub mod platform;
pub mod renderer;

pub mod measured {
    pub enum Span {
        Looks,
    }
    pub enum Kind {
        Textures,
    }
    pub fn spent<T>(_: Span, run: impl FnOnce() -> T) -> T {
        run()
    }
}
