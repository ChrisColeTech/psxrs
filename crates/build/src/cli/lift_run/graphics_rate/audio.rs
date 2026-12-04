//! The audio part of a progress line: what the devices were given in the interval, then a line
//! per device with its underruns, queue depth and drift (docs/11 A1, `os::PortUse`).

pub(super) fn lines(used: &os::AudioUse) -> String {
    let mut line = format!(
        "lift progress audio: {} devices opened so far; {} buffers ({} silent), {} ms of sound; \
         {} found their device with nothing left to play\n",
        used.opened, used.buffers, used.silent, used.milliseconds, used.empty
    );
    let millis = |micros: Option<i64>| {
        micros.map_or("unknown".to_owned(), |value| {
            format!("{:.1} ms", value as f64 / 1000.0)
        })
    };
    for port in &used.ports {
        let mean = port.depth_sum as f64 / port.buffers.max(1) as f64;
        line.push_str(&format!(
            "lift progress audio device {}: {} buffers, {} underruns ({} since open), queue \
             depth max {} mean {mean:.2}, drift {} (interval {} to {}){}\n",
            port.device,
            port.buffers,
            port.underruns,
            port.underruns_total,
            port.depth_max,
            millis(port.drift),
            millis(port.drift_min),
            millis(port.drift_max),
            if port.closed { ", closed" } else { "" }
        ));
    }
    line
}
