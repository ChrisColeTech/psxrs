//! Opt-in compute-to-draw boundary check. No per-dispatch waits.
use crate::model::Error;
use std::hash::{DefaultHasher, Hash, Hasher};

// 191400 submission 7790, actual draws 4–13 including repeated pipelines.
const COUNTS: [u32; 10] = [
    35136, 10092, 10692, 6219, 6921, 6990, 5286, 13809, 3435, 11979,
];
const MODULES: [u64; 2] = [0x67899446bd9789f9, 0x40e452571fb6c89a];

fn module(words: &[u32]) -> u64 {
    let mut hasher = DefaultHasher::new();
    words.hash(&mut hasher);
    hasher.finish()
}

#[derive(Default)]
pub(super) struct Boundary {
    pending: bool,
    settled: u64,
    drained: u64,
    position: usize,
    matched: u64,
}

impl Boundary {
    pub fn configured(value: Option<&str>) -> Option<Self> {
        (value == Some("1")).then(Self::default)
    }

    pub fn dispatched(&mut self) {
        self.pending = true;
        self.position = 0;
    }

    pub fn before(
        probe: &mut Option<Self>,
        retire: impl FnOnce() -> Result<bool, Error>,
    ) -> Result<(), Error> {
        let Some(it) = probe.as_mut().filter(|it| it.pending) else {
            return Ok(());
        };
        match retire() {
            Ok(true) => it.settled += 1,
            Ok(false) => it.drained += 1,
            Err(error) => {
                eprintln!("{}; failed before draw: {error}", it.line());
                return Err(error);
            }
        }
        it.pending = false;
        Ok(())
    }

    pub fn observe(&mut self, draw: &super::Draw, request: &super::request::DrawRequest) {
        self.advance(draw.count, draw.instances, || {
            let pixel = request.pixel.as_ref().map_or(0, |p| module(&p.spirv));
            [module(&request.vertex.spirv), pixel]
        });
    }

    // Only hash candidate shells. A match proves draw requests, not completion.
    fn advance(&mut self, count: u32, instances: u32, modules: impl FnOnce() -> [u64; 2]) {
        if count == COUNTS[0] {
            self.position = 0;
        }
        if instances != 1 || count != COUNTS[self.position] || modules() != MODULES {
            self.position = 0;
            return;
        }
        self.position += 1;
        if self.position == COUNTS.len() {
            self.position = 0;
            self.matched += 1;
            if self.matched == 1 {
                eprintln!("{}", self.line());
            }
        }
    }

    pub fn line(&self) -> String {
        format!(
            "draw settle: {} settled, {} already idle, {} matching ten-draw shell sequences",
            self.settled, self.drained, self.matched
        )
    }
}

#[cfg(test)]
#[path = "tests/draw_settle.rs"]
mod tests;
