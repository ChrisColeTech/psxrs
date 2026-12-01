//! An opt-in line per `sceNgs2SystemRender` (`PSXRS_NGS2_REPORT=1`), for reading what a
//! title's graph does: each mastering voice's state and whether anything reached it, how
//! many other voices play, and the loudest sample written.

use super::model::{Engine, RackKind};

const ENV: &str = "PSXRS_NGS2_REPORT";

pub(crate) fn line(engine: &Engine, system: u64, handles: &[u64], mixes: &[Vec<f32>]) {
    if std::env::var_os(ENV).is_none() {
        return;
    }
    let voices = handles
        .iter()
        .filter_map(|handle| engine.voices.get(handle));
    let (mut mastering, mut playing) = (Vec::new(), 0usize);
    for (handle, voice) in handles.iter().zip(voices) {
        if voice.kind == RackKind::Mastering {
            let state = format!("{handle:#x} {:?} sounding={}", voice.play, voice.sounding);
            mastering.push(state);
        } else if voice.play == super::model::Play::Playing {
            playing += 1;
        }
    }
    let samples = mixes.iter().flatten();
    let peak = samples.fold(0.0f32, |peak, sample| peak.max(sample.abs()));
    eprintln!(
        "ngs2 render: system {system:#x}, {} voices, {playing} other voices playing, \
         mastering [{}], output peak {peak}",
        handles.len(),
        mastering.join("; ")
    );
}
