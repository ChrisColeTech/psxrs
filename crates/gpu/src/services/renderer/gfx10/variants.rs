//! What a compile makes of a program, kept by its input but for the user words, and by the
//! words it read (`shader::UserReads`). A compile is a function of what it reads, so a draw
//! that has those words alike has the same product, whatever its other user words are (a
//! pointer to this frame's constants says nothing to the module, which reads it at run time).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError};

use shader::ShaderBinary;

use crate::services::kept::Kept;

/// How many products one input keeps, each for other words of the user data it read.
const VARIANTS: usize = 64;

/// One compile's input but for its user words, with a hash of its code.
#[derive(Clone)]
pub(super) struct Input {
    hash: u64,
    binary: ShaderBinary,
}

impl Input {
    /// The input with its user words made zeros: their count stays, a compile counts them.
    fn new(mut binary: ShaderBinary) -> Self {
        binary.registers.user_sgprs.fill(0);
        let mut hasher = DefaultHasher::new();
        binary.code.hash(&mut hasher);
        Self {
            hash: hasher.finish(),
            binary,
        }
    }
}

/// Equal inputs have equal code, so equal hashes.
impl PartialEq for Input {
    fn eq(&self, other: &Self) -> bool {
        self.hash == other.hash && self.binary == other.binary
    }
}

impl Eq for Input {}

impl Hash for Input {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(self.hash);
    }
}

/// A product, the user words it was made for and which of them it read: it is the product of
/// any draw that has those words alike (the others it never looked at, so they can't matter).
pub(super) struct Variant<T> {
    pub user: Vec<u32>,
    pub read: u64,
    pub value: T,
}

impl<T> Variant<T> {
    /// Whether `user` is alike in every word that was read, and as long. The last bit stands for
    /// every word from its place on.
    pub fn is_for(&self, user: &[u32]) -> bool {
        let last = u64::BITS as usize - 1;
        let alike = |index: usize| match index {
            index if index < last => self.user.get(index) == user.get(index),
            _ => self.user.get(last..) == user.get(last..),
        };
        self.user.len() == user.len()
            && (0..=last).all(|index| self.read >> index & 1 == 0 || alike(index))
    }
}

type Held<T> = Arc<Mutex<Vec<Variant<T>>>>;

/// The products by input.
pub(super) struct ByInput<T>(Kept<Input, Mutex<Vec<Variant<T>>>>);

/// What a lookup found: the product, or what keeping a new one needs.
pub(super) enum Found<T> {
    Hit(T),
    Miss(Box<Missed<T>>),
}

pub(super) struct Missed<T> {
    input: Input,
    held: Option<Held<T>>,
}

impl<T: Clone> ByInput<T> {
    pub fn new(limit: usize) -> Self {
        Self(Kept::new(limit))
    }

    /// The product kept for this binary's words, or what it takes to keep one.
    pub fn find(&mut self, binary: &ShaderBinary) -> Found<T> {
        let input = Input::new(binary.clone());
        let held = self.0.get(&input);
        if let Some(variants) = &held {
            let variants = variants.lock().unwrap_or_else(PoisonError::into_inner);
            let user = &binary.registers.user_sgprs;
            if let Some(found) = variants.iter().find(|it| it.is_for(user)) {
                return Found::Hit(found.value.clone());
            }
        }
        Found::Miss(Box::new(Missed { input, held }))
    }

    /// Keeps `value`, made for `user` having read `read`, where `missed` says.
    pub fn keep(&mut self, missed: Box<Missed<T>>, (user, read): (&[u32], u64), value: T) {
        let variant = Variant {
            user: user.to_vec(),
            read,
            value,
        };
        match missed.held {
            Some(variants) => {
                let mut variants = variants.lock().unwrap_or_else(PoisonError::into_inner);
                if variants.len() >= VARIANTS {
                    variants.remove(0);
                }
                variants.push(variant);
            }
            None => {
                self.0.add(missed.input, Mutex::new(vec![variant]));
            }
        }
    }
}

/// The binary a compile is made from: a copy that notes its own reads, not the caller's.
pub(super) fn fresh(binary: &ShaderBinary) -> ShaderBinary {
    let mut copy = binary.clone();
    copy.registers.user_reads = shader::UserReads::default();
    copy
}
