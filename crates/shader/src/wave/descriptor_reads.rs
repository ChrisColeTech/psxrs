//! Every V#, T# and S# a gfx7 compute program's instructions name, as paths into the
//! dispatch's words (`image_paths.rs`'s reaching definitions), for a record of what a dispatch
//! can read (`lane::dispatch_reads`, docs/waves/W1c.md §2). Nothing here changes what the wave
//! model emits.

use std::collections::HashMap;

use super::entry::WaveEntry;
use super::facts::Facts;
use super::image_paths::Paths;
use crate::constants::BUFFER_DESCRIPTOR_DWORDS;
use crate::model::{Class, Control, Error, Instruction, Operand, WordPath};

/// What a descriptor is.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum DescriptorKind {
    Buffer,
    /// An eight-word T#, or a four-word one (`r128`).
    Image {
        short: bool,
    },
    Sampler,
}

/// One descriptor an instruction reads: where its first word is, and what it is. `path` is
/// `None` when the program builds it in a way no path names (then a record can't hold it).
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct DescriptorRead {
    pub kind: DescriptorKind,
    pub path: Option<WordPath>,
    /// The instruction's byte in the program.
    pub at: usize,
}

impl DescriptorKind {
    pub fn dwords(self) -> usize {
        match self {
            Self::Buffer | Self::Sampler => BUFFER_DESCRIPTOR_DWORDS,
            Self::Image { short: true } => 4,
            Self::Image { short: false } => 8,
        }
    }
}

/// The descriptors `instructions` read, each distinct (kind, path) once, in program order.
pub(crate) fn descriptor_reads(
    instructions: &[Instruction],
    code: &[u8],
    resources: u32,
    group: [u32; 3],
) -> Result<Vec<DescriptorRead>, Error> {
    let entry = WaveEntry::of(resources, group)?;
    let facts = Facts::of(instructions, code)?;
    let paths = Paths::of(instructions, &facts, entry.user_sgprs);
    let mut found: Vec<DescriptorRead> = Vec::new();
    for (at, instruction) in instructions.iter().enumerate() {
        for (kind, operand) in operands(instruction, &facts.names[at]) {
            let path = paths.descriptor(operand, kind.dwords(), at);
            let read = DescriptorRead {
                kind,
                path,
                at: instruction.offset,
            };
            let seen = |it: &DescriptorRead| it.kind == read.kind && it.path == read.path;
            if read.path.is_none() || !found.iter().any(seen) {
                found.push(read);
            }
        }
    }
    Ok(found)
}

/// Each image instruction's T# path by its byte offset, where every way through the program's
/// own control flow to it leaves one (`image_paths.rs`). The lane path names a T# by it: its
/// if-converted registers may hold a write that no wave reaching the instruction ran (First
/// Light's `a2fcc356` reloads `s[12:13]` on one side of a branch; docs/waves/W2c.md §6).
pub(crate) fn image_paths(
    instructions: &[Instruction],
    code: &[u8],
    user_sgprs: u32,
) -> Result<HashMap<usize, WordPath>, Error> {
    let facts = Facts::of(instructions, code)?;
    let paths = Paths::of(instructions, &facts, user_sgprs);
    let mut found = HashMap::new();
    for (at, instruction) in instructions.iter().enumerate() {
        for (kind, operand) in operands(instruction, &facts.names[at]) {
            let image = matches!(kind, DescriptorKind::Image { .. });
            if let Some(path) = paths
                .descriptor(operand, kind.dwords(), at)
                .filter(|_| image)
            {
                found.insert(instruction.offset, path);
            }
        }
    }
    Ok(found)
}

/// The descriptor operands of one instruction.
fn operands(instruction: &Instruction, name: &str) -> Vec<(DescriptorKind, Operand)> {
    let sources = instruction.sources;
    match instruction.class {
        Class::Mubuf | Class::Mtbuf => vec![(DescriptorKind::Buffer, sources[1])],
        Class::Smrd if name.starts_with("s_buffer_load") => {
            vec![(DescriptorKind::Buffer, sources[0])]
        }
        Class::Mimg => {
            let short = matches!(instruction.control, Control::Image(it) if it.short_descriptor);
            let mut found = vec![(DescriptorKind::Image { short }, sources[1])];
            let filtered = name.contains("sample") || name.contains("gather");
            if filtered && matches!(sources[2], Operand::Sgpr(_)) {
                found.push((DescriptorKind::Sampler, sources[2]));
            }
            found
        }
        _ => Vec::new(),
    }
}
