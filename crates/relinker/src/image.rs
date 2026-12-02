use loader::model::{ElfImage, Generation};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CodeExtent {
    pub address: u64,
    pub size: usize,
}

#[derive(Clone, Debug)]
pub struct ModuleInput {
    pub path: String,
    pub main: bool,
    /// The title loads it while it runs, so it is not started with the program.
    pub late: bool,
    pub bytes: Vec<u8>,
    pub image: ElfImage,
    pub code_extents: Vec<CodeExtent>,
    pub protected_targets: Vec<u64>,
}

#[derive(Clone, Debug)]
pub struct RelinkInput {
    pub generation: Generation,
    pub title: String,
    pub title_id: String,
    pub modules: Vec<ModuleInput>,
}
