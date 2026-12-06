//! The APR part of a progress line: submissions finished and their mean and longest time from
//! submission, the file reads, what the engines' blocked heads waited for (engine, priority,
//! counter or word), and the counter writes by engine (`os::AprUse`); with the reads, where
//! they fell and the runs the read lanes fetched together (`os::ReadOrder`).

/// How many waits the line names.
const WAITS_SHOWN: usize = 4;

fn engine(name: &str) -> &str {
    name.strip_prefix("ampr-").unwrap_or(name)
}

pub(super) fn line(used: &os::AprUse, order: &os::ReadOrder) -> String {
    let idle = used.submitted == 0 && used.finished == 0 && used.amm.commands == 0;
    if idle && used.waits.is_empty() {
        return String::new();
    }
    let mean = used.latency_us as f64 / used.finished.max(1) as f64 / 1000.0;
    let waits: Vec<String> = used
        .waits
        .iter()
        .take(WAITS_SHOWN)
        .map(|(blocked, micros)| {
            let on = match blocked.on {
                os::Waited::Counter(index) => format!("counter {index}"),
                os::Waited::Word(address) => format!("word {address:#x}"),
            };
            let at = format!("{} p{}", engine(blocked.engine), blocked.priority);
            format!("{at} {on} {:.1} ms", *micros as f64 / 1000.0)
        })
        .collect();
    let writes: Vec<String> = used
        .writes
        .iter()
        .map(|(at, index, count)| format!("{} {index} x{count}", engine(at)))
        .collect();
    let or_none = |list: Vec<String>| match list.is_empty() {
        true => "none".to_owned(),
        false => list.join(", "),
    };
    let slowest = match used.slowest {
        Some(it) => format!(
            ", slowest {:.2} ms (file {} at {:#x}, {:#x} bytes)",
            it.us as f64 / 1000.0,
            it.file,
            it.offset,
            it.size
        ),
        None => String::new(),
    };
    let placed = order.sequential + order.near + order.far;
    let slowest = match (placed, order.runs) {
        (0, 0) => slowest,
        _ => format!(
            "{slowest}; {} sequential, {} near, {} far; {} runs of {} reads in {:.1} ms",
            order.sequential,
            order.near,
            order.far,
            order.runs,
            order.run_reads,
            order.run_us as f64 / 1000.0
        ),
    };
    let amm = match &used.amm.longest {
        Some((most, kind)) => format!(
            "; amm: {} maps in {:.1} ms, longest {:.2} ms ({kind})",
            used.amm.commands,
            used.amm.us as f64 / 1000.0,
            *most as f64 / 1000.0
        ),
        None => String::new(),
    };
    format!(
        "lift progress apr: {} submitted, {} finished (mean {mean:.2} ms, longest {:.2} ms); {} \
         reads, {} KiB in {:.1} ms ({:.1} ms in host files{slowest}); blocked: {}; counters \
         written: {}{amm}\n",
        used.submitted,
        used.finished,
        used.latency_max_us as f64 / 1000.0,
        used.reads,
        used.read_bytes / 1024,
        used.read_us as f64 / 1000.0,
        used.read_file_us as f64 / 1000.0,
        or_none(waits),
        or_none(writes)
    )
}

#[cfg(test)]
#[path = "../tests/graphics_rate_apr.rs"]
mod tests;
