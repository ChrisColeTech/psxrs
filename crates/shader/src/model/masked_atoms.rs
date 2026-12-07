//! The lane bits that say whether a mask image's texel has a word's bits (`masked_loads.rs`),
//! and constant folding of the lane predicates under what is assumed of them.

use super::{BinaryOp, Domain, LogicOp, Program, ValueId, ValueKind, ValueType};

const LESS: u8 = 1;
const EQUAL: u8 = 2;
const GREATER: u8 = 4;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Bit {
    No,
    Yes,
    Unknown,
}

impl Bit {
    pub fn of(known: bool) -> Self {
        if known { Self::Yes } else { Self::No }
    }

    fn not(self) -> Self {
        match self {
            Self::No => Self::Yes,
            Self::Yes => Self::No,
            Self::Unknown => Self::Unknown,
        }
    }
}

/// A compare `node` that is "`word & M(coordinates)` isn't zero" when its value is `set_when`,
/// in the lanes where `when` holds (a texel read under EXEC: the lanes that are off keep the
/// unmasked word, so there the compare says nothing).
pub(super) struct Atom {
    pub node: ValueId,
    pub set_when: bool,
    pub when: Option<ValueId>,
    pub mask: ValueId,
    pub word: ValueId,
    pub coordinates: Vec<ValueId>,
}

pub(super) fn kind(program: &Program, id: ValueId) -> Option<&ValueKind> {
    program.values.get(id.0 as usize).map(|value| &value.kind)
}

/// `word & texel` where `texel` is the first channel of a read of a mask image: the word,
/// the image, its coordinates and the channel.
fn masked(program: &Program, id: ValueId) -> Option<(ValueId, ValueId, Vec<ValueId>, ValueId)> {
    let ValueKind::Binary {
        op: BinaryOp::And,
        left,
        right,
    } = kind(program, id)?
    else {
        return None;
    };
    for (word, texel) in [(*left, *right), (*right, *left)] {
        let Some(ValueKind::Extract {
            vector,
            component: 0,
        }) = kind(program, texel)
        else {
            continue;
        };
        let read = kind(program, *vector);
        if let Some(ValueKind::Texel {
            image,
            coordinates,
            lod: None,
        }) = read
        {
            return Some((word, *image, coordinates.clone(), texel));
        }
    }
    None
}

/// The compare's operand: `masked`, or that selected on a lane bit over the plain channel.
fn operand(
    program: &Program,
    id: ValueId,
) -> Option<(ValueId, ValueId, Vec<ValueId>, Option<ValueId>)> {
    if let Some((word, image, coordinates, _)) = masked(program, id) {
        return Some((word, image, coordinates, None));
    }
    let ValueKind::Select {
        condition,
        if_true,
        if_false,
    } = kind(program, id)?
    else {
        return None;
    };
    let (word, image, coordinates, texel) = masked(program, *if_true)?;
    (texel == *if_false).then_some((word, image, coordinates, Some(*condition)))
}

pub(super) fn atoms(program: &Program) -> Vec<Atom> {
    let zero = |id: ValueId| matches!(kind(program, id), Some(ValueKind::Constant(0)));
    let mut found = Vec::new();
    for (index, value) in program.values.iter().enumerate() {
        let ValueKind::Compare {
            domain: Domain::Unsigned,
            mask,
            left,
            right,
        } = &value.kind
        else {
            continue;
        };
        // `0 ? x` and `x ? 0`: not equal, or greater (less) than, or equal.
        let (compared, bigger) = match (zero(*left), zero(*right)) {
            (true, _) => (*right, LESS),
            (_, true) => (*left, GREATER),
            _ => continue,
        };
        let set_when = match *mask {
            m if m == LESS | GREATER || m == bigger => true,
            EQUAL => false,
            _ => continue,
        };
        if let Some((word, image, coordinates, when)) = operand(program, compared) {
            let node = ValueId(index as u32);
            let mask = image;
            found.push(Atom {
                node,
                set_when,
                when,
                mask,
                word,
                coordinates,
            });
        }
    }
    found
}

/// Each lane bit's value when `assumed` are as given: constant folding of the logic that is
/// the lane predicates, `Unknown` everywhere else.
pub(super) fn evaluate(program: &Program, assumed: &[(ValueId, bool)]) -> Vec<Bit> {
    let mut bits: Vec<Bit> = Vec::with_capacity(program.values.len());
    for (index, value) in program.values.iter().enumerate() {
        let id = ValueId(index as u32);
        let at = |bits: &[Bit], of: ValueId| bits.get(of.0 as usize).copied();
        let bit = if let Some((_, given)) = assumed.iter().find(|it| it.0 == id) {
            Bit::of(*given)
        } else {
            match &value.kind {
                ValueKind::Flag(flag) => Bit::of(*flag),
                ValueKind::LogicNot { value } => at(&bits, *value).map_or(Bit::Unknown, Bit::not),
                ValueKind::Logic { op, left, right } => {
                    let (left, right) = (at(&bits, *left), at(&bits, *right));
                    let (and, or) = (*op == LogicOp::And, *op == LogicOp::Or);
                    let (no, yes) = (Some(Bit::No), Some(Bit::Yes));
                    if (and && (left == no || right == no)) || (or && left == no && right == no) {
                        Bit::No
                    } else if (or && (left == yes || right == yes))
                        || (and && left == yes && right == yes)
                    {
                        Bit::Yes
                    } else {
                        Bit::Unknown
                    }
                }
                ValueKind::Select {
                    condition,
                    if_true,
                    if_false,
                } if value.ty == ValueType::Bool => {
                    let arm = |of: ValueId| at(&bits, of).unwrap_or(Bit::Unknown);
                    let (a, b) = (arm(*if_true), arm(*if_false));
                    match at(&bits, *condition) {
                        Some(Bit::Yes) => a,
                        Some(Bit::No) => b,
                        _ if a == b => a,
                        // `c ? a : c` is `c AND a`, and `c ? c : b` is `c OR b`.
                        _ if if_false == condition && a == Bit::No => Bit::No,
                        _ if if_true == condition && b == Bit::Yes => Bit::Yes,
                        _ => Bit::Unknown,
                    }
                }
                _ => Bit::Unknown,
            }
        };
        bits.push(bit);
    }
    bits
}
