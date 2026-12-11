//! The buffer tables of a submit call: `count` draw command buffer addresses with their sizes
//! in bytes and, optionally, as many constant command buffers.
//! reference-matched: shadPS4Plus `gnmdriver/gnmdriver.cpp:2173-2192` (null draw tables, a zero
//! draw size, or any size over 0x3ffffc bytes: 0x80d11000).

use crate::gnm_packets::read;
use crate::{Args, CommandBuffer, RegistryError};

pub(crate) const INVALID_BUFFERS: u64 = 0x80d1_1000;
/// The largest command buffer, in bytes.
const SIZE_LIMIT: u32 = 0x3f_fffc;

pub(crate) type Pairs = Vec<(CommandBuffer, CommandBuffer)>;

fn addresses(args: &dyn Args, table: u64, count: usize) -> Result<Vec<u64>, RegistryError> {
    let words = read(args, table, count * 2)?;
    let pairs = words.as_chunks::<2>().0.iter();
    Ok(pairs
        .map(|pair| u64::from(pair[0]) | u64::from(pair[1]) << 32)
        .collect())
}

/// The (draw, constant) buffer pairs of a submit call, or the error code it answers.
pub(crate) fn pairs(args: &dyn Args) -> Result<Result<Pairs, u64>, RegistryError> {
    pairs_from(args, 0)
}

/// The same, for the `...ForWorkload` form whose `workload` argument shifts every field by one.
pub(crate) fn pairs_from(
    args: &dyn Args,
    base: usize,
) -> Result<Result<Pairs, u64>, RegistryError> {
    let integer = |index| args.integer(base + index).unwrap_or(0);
    let count = integer(0) as u32 as usize;
    let (draws, draw_sizes, constants, constant_sizes) =
        (integer(1), integer(2), integer(3), integer(4));
    if draws == 0 || draw_sizes == 0 {
        return Ok(Err(INVALID_BUFFERS));
    }
    let sizes = read(args, draw_sizes, count)?;
    let extra_sizes = match constant_sizes {
        0 => vec![0; count],
        table => read(args, table, count)?,
    };
    let too_large = |size: &u32| *size > SIZE_LIMIT;
    if sizes.iter().any(|size| *size == 0 || too_large(size)) || extra_sizes.iter().any(too_large) {
        return Ok(Err(INVALID_BUFFERS));
    }
    let draw = addresses(args, draws, count)?;
    let extra = match constants {
        0 => vec![0; count],
        table => addresses(args, table, count)?,
    };
    let buffer = |address, bytes| CommandBuffer { address, bytes };
    Ok(Ok((0..count)
        .map(|index| {
            let constant = match extra[index] {
                0 => buffer(0, 0),
                address => buffer(address, extra_sizes[index]),
            };
            (buffer(draw[index], sizes[index]), constant)
        })
        .collect()))
}
