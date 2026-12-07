//! What one gfx10 (PS5) command packet asks for, as plain values. `formats::gfx10` makes them
//! from words, and the gfx10 queue runs them. `surfaces` has the render targets' memory, and
//! `descriptors` a draw's textures and samplers.

pub mod descriptors;
pub mod guest_map;
pub mod stored_images;
pub mod surfaces;
mod target_image;
mod texture_formats;
mod texture_shape;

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

/// Where a `DMA_DATA` takes its bytes from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DmaSource {
    /// Guest memory at this address.
    Memory(u64),
    /// This 32-bit value, repeated.
    Fill(u32),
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
    /// when `bytes` is 0. With `clock`, the value is the reference clock when it runs.
    Release {
        address: u64,
        value: u64,
        bytes: usize,
        clock: bool,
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
    /// `INDEX_BUFFER_SIZE`: the indices the index base holds.
    IndexCount(u32),
    /// `SET_BASE`: where indirect draws' (or dispatches') arguments are counted from.
    IndirectBase {
        dispatch: bool,
        address: u64,
    },
    /// `DRAW_INDEX_2`: an indexed draw from its own index address, the index base unchanged.
    DrawListed {
        address: u64,
        count: u32,
        initiator: u32,
    },
    /// `DRAW_INDIRECT` / `DRAW_INDEX_INDIRECT`: a draw whose arguments are at `offset` from the
    /// draw base. `registers` names the shader registers that get the base vertex (bits
    /// 0-15), the draw index (16-31, with bit 60) and the first instance (32-47); `0x280` is
    /// none.
    DrawIndirect {
        indexed: bool,
        offset: u32,
        registers: u64,
        initiator: u32,
    },
    /// `DISPATCH_DIRECT`: thread groups in x, y and z (threads, when the initiator says so).
    Dispatch {
        groups: [u32; 3],
        initiator: u32,
    },
    /// `DMA_DATA`: `bytes` bytes from the source to `destination`; none is a prefetch, which
    /// moves nothing.
    Dma {
        source: DmaSource,
        destination: Option<u64>,
        bytes: u32,
    },
    /// `DISPATCH_INDIRECT`: the groups are in memory, at an offset from the dispatch base on
    /// the graphics queue, at an address on a compute queue.
    DispatchIndirect {
        at: u64,
        from_base: bool,
        initiator: u32,
    },
}
