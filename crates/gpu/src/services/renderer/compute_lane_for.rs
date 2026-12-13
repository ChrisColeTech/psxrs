//! What a lane module is compiled for beyond its program (docs/waves/W2c.md §2), each read
//! from the dispatch's own descriptors in guest memory: the module is compiled once to learn
//! where they are, then for them.

use os::GuestAccess;
use shader::{BoundMemory, FetchedWord, ImageResource, UntypedFormat, WordPath};
use shader::{DispatchInputs, DispatchModule, FetchedBuffer, ShaderBinary, TexelNumber};

use super::stages::words_at;
use crate::services::platform::LaneRange;

/// The compiles a lane dispatch may need: planning (or, refused, `unassumed`), for its
/// descriptors, for its T#s' texel numbers (read from a module compiled for the T#s).
pub(crate) const COMPILES: usize = 3;

/// Whether the module uses the Global Data Share.
pub(crate) fn uses_gds(module: &DispatchModule) -> bool {
    let mut block = module.program().block.iter();
    block.any(|op| matches!(op, shader::Operation::Shared { gds: true, .. }))
}

/// A T#'s first word's place, and its words.
type Table = (WordPath, Vec<u32>);

/// A T#'s type field, in its fourth word.
pub(super) const TYPE_FIELD: u32 = 0xf << 28;

/// The inputs discovered by planning. `tables: None` assumes 2D to find image
/// paths. Direct T# types are keyed separately, including on `unassumed`.
#[derive(Clone, Debug, Default, Eq, Hash, PartialEq)]
pub(crate) struct LaneFor {
    pub numbers: Vec<(u32, TexelNumber)>,
    pub formats: Vec<UntypedFormat>,
    pub tables: Option<Vec<Table>>,
    pub stores: Vec<(usize, [u32; 2])>,
    /// Where each stored image keeps the program's channels, where not in order
    /// (`compute_store_orders.rs`): found with the texel numbers.
    pub orders: Vec<(u32, shader::store_order::StoreOrder)>,
    /// The bindings the module decodes sRGB for (`degamma.rs`): found with the texel numbers.
    pub degamma: Vec<u32>,
    /// The dwords of each binding the module loads constant dwords of, as far as its loads
    /// reach (`known_dwords`): those loads are compiled unguarded.
    pub lengths: Vec<(u32, u32)>,
}

impl LaneFor {
    /// Try the actual user descriptors when assuming 2D fails.
    pub fn unassumed(mut self) -> Self {
        self.tables = Some(Vec::new());
        self
    }

    /// `binary` set up to be compiled for this.
    pub fn binary(&self, binary: &ShaderBinary) -> ShaderBinary {
        let mut binary = binary.clone();
        binary.registers.texel_numbers = self.numbers.clone();
        binary.registers.untyped_formats = self.formats.clone();
        binary.registers.assume_2d_images = self.tables.is_none();
        binary.registers.tables = self.tables.clone().unwrap_or_default();
        binary.registers.store_formats = self.stores.clone();
        binary.registers.store_orders = self.orders.clone();
        binary.registers.degamma = self.degamma.clone();
        binary.registers.buffer_dwords = self.lengths.clone();
        binary
    }
}

/// Limit known lengths to constant reach; loads beyond a short range stay guarded.
pub(super) fn known_dwords(module: &DispatchModule, bindings: &[BoundMemory]) -> Vec<(u32, u32)> {
    let reach = module.constant_reach().into_iter();
    let bound = |binding: u32| bindings.iter().find(|it| it.binding == binding);
    reach
        .filter_map(|(binding, end)| {
            let dwords = u32::try_from(bound(binding)?.range.bytes / 4).unwrap_or(u32::MAX);
            Some((binding, dwords.min(end)))
        })
        .collect()
}

/// The bindings a lane module decodes sRGB for, from the S#s and T#s the dispatch binds
/// (an S# the program builds in registers among them).
pub(super) fn degamma(inputs: &DispatchInputs<'_>) -> Vec<u32> {
    let samplers = inputs
        .samplers
        .iter()
        .map(|(binding, words)| (*binding, words[0]));
    super::degamma::bindings(samplers, inputs.images.iter().copied())
}

/// Direct user-word spans. A refused 2D plan (e.g. one coordinate) has no
/// module, so use the shader's path analysis before caching `unassumed`.
pub(super) fn direct_images(
    plan: Option<&DispatchModule>,
    binary: &ShaderBinary,
    resources: u32,
) -> Vec<(usize, usize)> {
    let span = |path: &WordPath, count| {
        let at = usize::from(path.register);
        path.hops.is_empty().then_some((at, at + count))
    };
    if let Some(module) = plan {
        let images = module.resources().images.iter();
        let direct = |i: &ImageResource| span(&i.location, if i.short_descriptor { 4 } else { 8 });
        return images.filter_map(direct).collect();
    }
    let image = |read: shader::DescriptorRead| match read.kind {
        shader::DescriptorKind::Image { .. } => span(&read.path?, read.kind.dwords()),
        _ => None,
    };
    let reads = shader::dispatch_reads(binary, resources).unwrap_or_default();
    reads.into_iter().filter_map(image).collect()
}

/// Table T#s need their type field supplied to the compiler. Direct ones use user data.
pub(super) fn image_tables(
    module: &DispatchModule,
    user: &[u32],
    guest: &dyn GuestAccess,
) -> Result<Vec<Table>, String> {
    let images = module.resources().images.iter();
    let tabled = images.filter(|it| !it.location.hops.is_empty());
    let words = |it: &ImageResource| {
        let count = if it.short_descriptor { 4 } else { 8 };
        let mut words = words_at(&it.location, user, guest, count)
            .map_err(|error| format!("the T# at {}: {error:?}", it.location))?;
        for (index, word) in words.iter_mut().enumerate() {
            *word &= if index == 3 { TYPE_FIELD } else { 0 };
        }
        Ok((it.location.clone(), words))
    };
    tabled.map(words).collect()
}

/// Each untyped load's format from word 3 of its V#.
pub(super) fn untyped_formats(
    module: &DispatchModule,
    user: &[u32],
    guest: &dyn GuestAccess,
) -> Result<Vec<UntypedFormat>, String> {
    let paths = module.program().untyped.iter();
    let format = |path| {
        let words = words_at(path, user, guest, 4).map_err(|error| format!("{error:?}"))?;
        let word = words.get(3).copied().unwrap_or_default();
        UntypedFormat::of_gfx7(word).map_err(|error| error.to_string())
    };
    paths.map(format).collect()
}

/// Each buffer binding's guest range for the runner (`platform/wave_lane.rs`): a formatted
/// load's, or an empty range's, binding is padded as the module expects
/// (`FetchedBuffer::binding_bytes`), and never written back.
pub(crate) fn lane_ranges(module: &DispatchModule, inputs: &DispatchInputs<'_>) -> Vec<LaneRange> {
    let accesses = module.accesses().iter();
    let stored = |binding: u32| (accesses.clone()).any(|it| it.stores && it.binding == binding);
    let fetched = |binding: u32| inputs.fetched.iter().any(|it| it.0 == binding);
    let ranges = inputs.memory.iter().map(|bound| {
        let (binding, range) = (bound.binding, bound.range);
        let reach = u32::try_from(range.bytes).unwrap_or(u32::MAX);
        let padded = fetched(binding) || range.bytes == 0;
        LaneRange {
            binding,
            address: range.address,
            bytes: range.bytes,
            stored: stored(binding) && !fetched(binding),
            padded: padded.then(|| FetchedBuffer::binding_bytes(0, reach).into()),
            before: before_word(module, binding),
        }
    });
    ranges.collect()
}

/// Store ranges for live reads; an unnamed store or GDS may write anywhere.
pub(crate) fn lane_stores(
    module: &DispatchModule,
    ranges: &[LaneRange],
    gds: bool,
) -> Option<Vec<(u64, u64)>> {
    let named = |binding: u32| ranges.iter().any(|it| it.stored && it.binding == binding);
    let mut stores = module.accesses().iter().filter(|it| it.stores);
    if gds || !stores.all(|it| named(it.binding)) {
        return None;
    }
    let reach = |it: &LaneRange| (it.address, it.padded.unwrap_or(0).max(it.bytes));
    Some(ranges.iter().filter(|it| it.stored).map(reach).collect())
}

/// The word that tells the module how far before its range `binding` starts, and the step:
/// a formatted load's start (any byte), or a buffer's offset word (whole dwords).
fn before_word(module: &DispatchModule, binding: u32) -> Option<(u32, u64)> {
    let plan = module.resources();
    let fetched = plan.fetched.iter().find(|it| it.binding == binding);
    if let Some(fetched) = fetched {
        return Some((fetched.first_word + FetchedWord::Start as u32, 1));
    }
    let position = plan.buffers.iter().position(|it| it.binding == binding)?;
    let first = plan.offsets?;
    Some((first + u32::try_from(position).ok()?, 4))
}
