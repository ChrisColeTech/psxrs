//! The eight forms of `sceKernelAprResolveFilepaths*` and where each takes its arguments.

use crate::Args;

/// A form by what it takes: a prefix first, sizes after the ids, and a result per path (the
/// `ForEach` forms) instead of an error index.
#[derive(Clone, Copy)]
pub(super) struct Form {
    prefix: bool,
    sizes: bool,
    each: bool,
}

const fn form(prefix: bool, sizes: bool, each: bool) -> Form {
    Form {
        prefix,
        sizes,
        each,
    }
}

macro_rules! named {
    ($form:literal) => {
        concat!("sceKernelAprResolveFilepaths", $form)
    };
}

pub(super) const FORMS: [(&str, &str, Form); 8] = [
    ("WT-5NKy42fw", named!("ToIds"), form(false, false, false)),
    (
        "gEpBkcwxUjw",
        named!("ToIdsAndFileSizes"),
        form(false, true, false),
    ),
    (
        "i3HWvW35jao",
        named!("WithPrefixToIds"),
        form(true, false, false),
    ),
    (
        "w5fcCG+t31g",
        named!("WithPrefixToIdsAndFileSizes"),
        form(true, true, false),
    ),
    (
        "eYAh2vlCY-U",
        named!("ToIdsForEach"),
        form(false, false, true),
    ),
    (
        "QzB4O+bJQyA",
        named!("ToIdsAndFileSizesForEach"),
        form(false, true, true),
    ),
    (
        "VB-BtuIW8Xc",
        named!("WithPrefixToIdsForEach"),
        form(true, false, true),
    ),
    (
        "C+Khtbbx2g8",
        named!("WithPrefixToIdsAndFileSizesForEach"),
        form(true, true, true),
    ),
];

impl Form {
    /// The arguments in order: prefix, list, count, ids, sizes, error index, results (0 for
    /// the ones the form doesn't take).
    pub(super) fn arguments(self, args: &dyn Args) -> [u64; 7] {
        let mut next = 0;
        let mut take = |taken: bool| {
            let value = args.integer(next).filter(|_| taken).unwrap_or(0);
            next += usize::from(taken);
            value
        };
        let (prefix, list, count, ids) = (take(self.prefix), take(true), take(true), take(true));
        let (sizes, error_index) = (take(self.sizes), take(!self.each));
        let results = take(self.each);
        [prefix, list, count, ids, sizes, error_index, results]
    }

    pub(super) fn arity(self) -> usize {
        4 + usize::from(self.prefix) + usize::from(self.sizes)
    }
}
