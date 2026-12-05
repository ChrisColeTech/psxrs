//! What the disk says about a game, gathered once (`services::build_facts`): the statuses, cards,
//! menus and filters decide from these.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Facts {
    /// its build is there and was made from its source
    pub has_build: bool,
    /// its source exists
    pub source_available: bool,
    pub build_incomplete: bool,
}

impl Facts {
    /// Play can start it: its build is there.
    pub fn playable(&self) -> bool {
        self.has_build
    }
}
