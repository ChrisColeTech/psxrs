//! One draw as a draw packet states it; everything else a draw needs is in the registers.

/// Where a draw's indices come from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Indices {
    /// The GPU counts 0, 1, 2, ...
    Generated,
    /// An index buffer in guest memory: its address, whether an index is 32 bits wide (else
    /// 16), and the first index used.
    Buffer {
        address: u64,
        wide: bool,
        first: u32,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Draw {
    pub indices: Indices,
    /// How many indices the draw consumes.
    pub count: u32,
    pub instances: u32,
}
