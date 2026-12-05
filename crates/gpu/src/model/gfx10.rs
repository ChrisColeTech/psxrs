//! What one gfx10 (PS5) command packet asks for, as plain values. `formats::gfx10` makes them
//! from words, and the gfx10 queue runs them. `surfaces` has the render targets' memory, and
//! `descriptors` a draw's textures and samplers.

pub mod descriptors;
pub mod surfaces;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Bank {
    Context,
    Shader,
    UserConfig,
}

/// What a context-state packet does to the context registers. No other bank takes part.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContextOperation {
    Clear,
    Push,
    Pop,
    PushClear,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DrawSource {
    /// `DRAW_INDEX_AUTO`: the vertices are numbered in order.
    Generated,
    /// `DRAW_INDEX_OFFSET_2`: indices from the index base, from this one on.
    Indexed { first: u32 },
}

/// A flip or a wait names the port, then the buffer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Command<'a> {
    /// Fillers, plain `NOP`s and the library's wait notes: no effect.
    Nothing,
    /// Partial flushes and cache acquires. Packets run one at a time, in order, so each is
    /// already done when it is reached.
    Ordering,
    ContextState(ContextOperation),
    Registers {
        bank: Bank,
        first: u32,
        values: &'a [u32],
    },
    /// `count` (register, value) pairs, read when the packet runs.
    Table {
        bank: Bank,
        address: u64,
        count: u32,
    },
    IndexBase(u64),
    Instances(u32),
    Draw {
        source: DrawSource,
        count: u32,
        initiator: u32,
    },
    WaitSafe {
        port: u32,
        buffer: u32,
    },
    Flip {
        port: u32,
        buffer: u32,
        mode: u32,
        argument: i64,
    },
    Write {
        address: u64,
        values: &'a [u32],
    },
    /// The end of the pipe. The low `bytes` bytes of `value` are written at `address`; none
    /// when `bytes` is 0.
    Release {
        address: u64,
        value: u64,
        bytes: usize,
    },
    /// A wait until memory compares as asked; `wide` compares 64 bits.
    Wait {
        address: u64,
        function: u32,
        reference: u64,
        mask: u64,
        wide: bool,
    },
    /// `INDIRECT_BUFFER`: run `words` words at `address`. A call returns to the next packet; a
    /// chain replaces the buffer it is in.
    Jump {
        address: u64,
        words: u32,
        chain: bool,
    },
    /// `COND_EXEC`: skip the next `count` words when the word at `address` is 0.
    Skip {
        address: u64,
        count: u32,
    },
    /// `REWIND`: the parser holds until the packet is valid, then reads the rest of its buffer
    /// again from memory.
    Rewind {
        valid: bool,
    },
}
