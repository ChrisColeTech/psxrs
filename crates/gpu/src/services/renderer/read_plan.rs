//! Immutable descriptor structure owned by a compiled module, never resolved addresses/bytes.
use crate::constants::{PREPARE_SCRATCH_BYTES, READ_PLAN_RANGE};
use crate::model::Error;
use os::GuestAccess;
use shader::{FetchAttribute, ResourcePlan, WordPath};

#[path = "read_resolve.rs"]
mod resolve;

#[derive(Debug)]
struct Field {
    path: WordPath,
    count: usize,
}

#[derive(Debug, Default)]
pub(super) struct Plan {
    fields: Vec<Field>,
}

#[derive(Default)]
struct Words {
    value: [u32; 8],
    count: usize,
    error: Option<Error>,
}

#[derive(Default, Debug)]
pub(super) struct Scratch {
    locations: Vec<(u64, usize)>,
    words: Vec<Words>,
    bytes: Vec<u8>,
}

impl std::fmt::Debug for Words {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("draw words")
    }
}

pub(super) struct Cursor<'a> {
    words: &'a mut [Words],
    next: usize,
}
impl Cursor<'_> {
    pub fn next(&mut self) -> Result<&[u32], Error> {
        let word = self
            .words
            .get_mut(self.next)
            .ok_or_else(|| Error::Request(READ_PLAN_RANGE.into()))?;
        self.next += 1;
        if let Some(error) = word.error.take() {
            return Err(error);
        }
        Ok(&word.value[..word.count])
    }
}

impl Plan {
    pub fn new(fields: impl IntoIterator<Item = (WordPath, usize)>) -> Self {
        Self {
            fields: fields
                .into_iter()
                .map(|(path, count)| Field { path, count })
                .collect(),
        }
    }
    /// Each field's place and how many words it reads there.
    pub fn paths(&self) -> impl Iterator<Item = (&WordPath, usize)> {
        self.fields.iter().map(|field| (&field.path, field.count))
    }

    pub fn bindings(plan: &ResourcePlan) -> Self {
        let buffers = plan.buffers.iter().map(|r| (r.location.clone(), 4));
        let images = plan
            .images
            .iter()
            .map(|r| (r.location.clone(), if r.short_descriptor { 4 } else { 8 }));
        let samplers = plan.samplers.iter().map(|r| (r.location.clone(), 4));
        let words = plan.words.iter().map(|r| (r.location.clone(), 1));
        Self::new(buffers.chain(images).chain(samplers).chain(words))
    }
    pub fn images(plan: &ResourcePlan) -> Self {
        Self::new(
            plan.images
                .iter()
                .filter(|r| !r.location.hops.is_empty())
                .map(|r| (r.location.clone(), if r.short_descriptor { 4 } else { 8 })),
        )
    }
    pub fn streams(plan: &ResourcePlan, fetch: &[FetchAttribute]) -> Self {
        Self::new(
            plan.vertex_inputs
                .iter()
                .filter_map(|input| fetch.get(input.fetch_index as usize))
                .map(|a| {
                    (
                        WordPath::user_data(a.table_register).behind(a.table_dword),
                        4,
                    )
                }),
        )
    }
    /// Resolved bytes and pointer values are scoped to this call, including on failure.
    pub fn with<T>(
        &self,
        scratch: &mut Scratch,
        user: &[u32],
        memory: &dyn GuestAccess,
        use_words: impl FnOnce(&mut Cursor<'_>) -> Result<T, Error>,
    ) -> Result<T, Error> {
        scratch.prepare(self, user, memory);
        let result = use_words(&mut Cursor {
            words: &mut scratch.words,
            next: 0,
        });
        scratch.clear();
        result
    }

    /// Reads the words into `scratch` and leaves them there, for a draw's first pass to look
    /// at (`values`) and its second to use once (`cursor`): one read of them for both.
    pub fn prepare(&self, scratch: &mut Scratch, user: &[u32], memory: &dyn GuestAccess) {
        scratch.clear();
        scratch.prepare(self, user, memory);
    }
}

impl Scratch {
    /// The prepared words, each with its error as `Cursor::next` gives it.
    pub fn cursor(&mut self) -> Cursor<'_> {
        Cursor {
            words: &mut self.words,
            next: 0,
        }
    }

    /// Each prepared word's values, or `None` where its error is, which is left for `cursor`.
    pub fn values(&self) -> impl Iterator<Item = Option<&[u32]>> {
        self.words
            .iter()
            .map(|words| words.error.is_none().then(|| &words.value[..words.count]))
    }

    fn clear(&mut self) {
        self.locations.clear();
        self.words.clear();
        self.bytes.clear();
        let retained = self
            .locations
            .capacity()
            .saturating_mul(size_of::<(u64, usize)>())
            .saturating_add(self.words.capacity().saturating_mul(size_of::<Words>()))
            .saturating_add(self.bytes.capacity());
        if retained > PREPARE_SCRATCH_BYTES {
            *self = Self::default();
        }
    }
}

#[cfg(test)]
#[path = "tests/read_plan.rs"]
mod tests;
