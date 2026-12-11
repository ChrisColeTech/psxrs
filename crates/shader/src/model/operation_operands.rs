//! The values an effect reads (`Operation::operands`).

use super::{Operation, ValueId};

impl Operation {
    pub fn operands(&self) -> Vec<ValueId> {
        match self {
            Self::StoreDword {
                resource,
                byte_offset,
                value,
                guard,
                update,
            } => [Some(*resource), Some(*byte_offset), Some(*value), *guard]
                .into_iter()
                .chain(update.map(|update| Some(update.inside)))
                .chain(update.map(|update| update.op.compare()))
                .flatten()
                .collect(),
            Self::StoreTexel {
                image,
                coordinates,
                level,
                values,
                guard,
            } => [*image]
                .into_iter()
                .chain(coordinates.iter().copied())
                .chain(*level)
                .chain(values.iter().copied())
                .chain(*guard)
                .collect(),
            Self::AtomicTexel {
                image,
                coordinates,
                op,
                value,
                guard,
                ..
            } => [*image]
                .into_iter()
                .chain(coordinates.iter().copied())
                .chain([*value])
                .chain(op.compare())
                .chain(*guard)
                .collect(),
            Self::Export { values, guard, .. } => {
                values.iter().chain([guard]).flatten().copied().collect()
            }
            Self::Discard { unless } => vec![*unless],
            Self::Shared {
                dword,
                value,
                compare,
                guard,
                ..
            } => [Some(*dword), Some(*value), *compare, *guard]
                .into_iter()
                .flatten()
                .collect(),
            Self::Barrier { .. } | Self::End => Vec::new(),
        }
    }
}
