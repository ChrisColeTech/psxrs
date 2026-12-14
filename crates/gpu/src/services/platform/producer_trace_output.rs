//! Deferred, delimited text. A missing footer means the output itself is incomplete.

use super::super::{Binding, Placement, Window};
use std::io::{self, Write};

impl Window {
    pub(super) fn write(
        &self,
        out: &mut impl Write,
        last: u64,
        retired: u64,
        uncertain: bool,
    ) -> io::Result<()> {
        let Some(((first, _), (end, _))) = self.lanes.first().zip(self.lanes.last()) else {
            return writeln!(out, "producers incomplete empty");
        };
        let stale = end.run != last || end.run <= retired;
        let age = if stale { "stale" } else { "tail" };
        let uncertain = uncertain || stale;
        writeln!(
            out,
            "producers begin runs={}:{} age={age} uncertain={uncertain} \
             retired={} scratch={:#x} dispatches={} bindings={}",
            first.run,
            end.run,
            first.retired,
            first.scratch,
            self.lanes.len(),
            self.bindings.len()
        )?;
        for (lane, range) in &self.lanes {
            writeln!(
                out,
                "producer lane run={} ordinal={} cmd={:#x} program={:08x} key={:016x} \
                 groups={:?} bindings={}",
                lane.run,
                lane.ordinal,
                lane.command,
                lane.program,
                lane.key,
                lane.groups,
                range.len()
            )?;
            for binding in &self.bindings[range.clone()] {
                binding.write(out)?;
            }
        }
        writeln!(out, "producers end runs={}:{}", first.run, end.run)
    }
}

impl Binding {
    fn write(&self, out: &mut impl Write) -> io::Result<()> {
        let read = self.logical.max(self.padded.unwrap_or(0));
        let store = if self.stored { self.logical } else { 0 };
        write!(
            out,
            "producer b{} guest={:#x} logical={} padded={:?} read={read} store={store} \
             offset={} size={} ",
            self.index, self.guest, self.logical, self.padded, self.offset, self.size
        )?;
        match self.place {
            Placement::Copy { spans, filled } => {
                writeln!(out, "copy spans={spans} filled={filled}")
            }
            Placement::Kept { filled } => writeln!(out, "kept filled={filled}"),
            Placement::Direct { buffer, prefix } => {
                writeln!(out, "direct buffer={buffer:#x} prefix={prefix}")
            }
        }
    }
}
