/// A compute module cut at its last group barrier (`passes/cut.rs`): two dispatches over the
/// same bindings in place of one, `first` then `second`, with one more storage buffer at
/// `binding` holding `group_dwords` for each group (group `g` at dword `g * group_dwords`,
/// groups numbered x first): its `dwords` of shared memory, then `carried` values a thread
/// (`backend/spirv/group_memory.rs`). The first writes it, the second reads and writes it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CutForms {
    pub first: Vec<u32>,
    pub second: Vec<u32>,
    pub binding: u32,
    pub dwords: u32,
    pub carried: u32,
    pub group_dwords: u32,
}

impl super::DispatchModule {
    /// The module's two halves, or why it stays one dispatch.
    pub fn cut(&self) -> Result<&CutForms, &str> {
        self.shader.cut.as_ref().map_err(String::as_str)
    }
}

impl CutForms {
    /// The bytes the group-memory buffer needs for `groups`.
    pub fn bytes(&self, groups: [u32; 3]) -> u64 {
        let groups: u64 = groups.iter().map(|it| u64::from(*it)).product();
        groups * u64::from(self.group_dwords) * 4
    }
}
