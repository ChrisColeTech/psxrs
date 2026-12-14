//! The close path owns the trace. Keep keys private, compare totals with
//! the existing miss rows, and issue one write outside the renderer lock.

use std::io::{self, Write};

use super::{Counts, Trace};

impl Trace {
    pub(in crate::services::renderer::sources::miss) fn write_replay(
        &self,
        out: &mut impl Write,
    ) -> io::Result<()> {
        let Some(r) = &self.replay else {
            return Ok(());
        };
        let c = &r.actual;
        let made = c.attempts - c.failed;
        let absent = c.attempts - c.changed - c.read_failed;
        let rows_match = self.dropped == 0 && Counts::from_rows(&self.rows) == *c;
        let valid = rows_match
            && r.lookups == r.present + absent
            && r.presence_errors == 0
            && r.action_errors == 0
            && r.victim_errors == 0
            && r.paired_bytes == c.bytes;
        let line = format!(
            "draw-replay map={} primary={} capacity={} lookups={} hits={} present={} \
             shadow_present={} attempts={} absent={absent} changed={} read_failed={} \
             failed={} inserted={} shadow_inserted={} replaced={} shadow_replaced={} \
             evicted={} shadow_evicted={} shared_bytes={} paired_bytes={} \
             presence_errors={} action_errors={} victim_errors={} rows_match={} valid={}\n",
            self.id,
            r.primary,
            r.limit,
            r.lookups,
            r.lookups.saturating_sub(c.attempts),
            r.present,
            r.shadow_present,
            c.attempts,
            c.changed,
            c.read_failed,
            c.failed,
            made - c.replaced,
            made - r.shadow_replaced,
            c.replaced,
            r.shadow_replaced,
            c.evicted,
            r.shadow_evicted,
            c.bytes,
            r.paired_bytes,
            r.presence_errors,
            r.action_errors,
            r.victim_errors,
            u8::from(rows_match),
            u8::from(valid)
        );
        out.write_all(line.as_bytes())
    }
}
