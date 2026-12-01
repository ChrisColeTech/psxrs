//! `sceNgs2SystemRender`: one grain of every voice of a system, sources before the voices
//! they feed, and each playing mastering voice's result written to its render buffer as
//! 16-bit or float PCM (a buffer nothing reached is silence). A voice mixes only while it
//! plays; a port with volume 0 or no target carries nothing.
//! reference-matched: rps5e `crates/ps5hle/src/audio/ngs2/engine.rs:1986-2060` (a voice's
//! grain: its own samples, then its inputs), `:2063-2115` (a port: volume times the matrix
//! level `[target * sources + source]`, or the default map), `:2573-2690` (the outputs: the
//! mastering matrix `[source * outputs + output]`, the LFE gain on channel 3 of six or more,
//! rounding to 16 bits; a stopped voice empties after the grain).

use super::channel_map;
use super::control::refuse;
use super::layout::{INVALID_SYSTEM_HANDLE, PCM_F32, PCM_I16};
use super::model::{Engine, Play, RackKind};
use crate::{Args, RegistryError};

const NAME: &str = "sceNgs2SystemRender";
const LFE: usize = 3;

/// One `SceNgs2RenderBufferInfo`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Output {
    pub buffer: u64,
    pub bytes: u64,
    pub kind: u32,
    pub channels: usize,
}

pub(crate) fn render(
    engine: &mut Engine,
    args: &dyn Args,
    system: u64,
    outputs: &[Output],
) -> Result<u64, RegistryError> {
    let Some(grain) = engine.systems.get(&system).map(|system| system.grain) else {
        return Ok(INVALID_SYSTEM_HANDLE);
    };
    let rate = engine.systems.get(&system).map_or(0, |system| system.rate);
    let handles = engine.voices_of(system);
    for handle in &handles {
        if let Some(voice) = engine.voices.get_mut(handle) {
            voice.rendered = false;
        }
    }
    let mut mixes: Vec<Vec<f32>> = outputs
        .iter()
        .map(|output| vec![0.0; grain * output.channels])
        .collect();
    for handle in &handles {
        voice_grain(engine, args, *handle, grain, rate)?;
        let Some(voice) = engine.voices.get(handle) else {
            continue;
        };
        if voice.kind != RackKind::Mastering || !voice.sounding {
            continue;
        }
        let (Some(output), Some(mix)) = (outputs.get(voice.output), mixes.get_mut(voice.output))
        else {
            continue;
        };
        for target in 0..output.channels {
            for source in 0..voice.channels {
                let level = match voice.output_matrix.is_empty() {
                    true if source == target => 1.0,
                    true => 0.0,
                    false => *voice
                        .output_matrix
                        .get(source * output.channels + target)
                        .unwrap_or(&0.0),
                };
                let lfe = source == LFE && voice.channels >= 6;
                let level = level * if lfe { voice.gains.1 } else { voice.gains.0 };
                let run = &voice.samples[source * grain..(source + 1) * grain];
                for (frame, sample) in mix.chunks_exact_mut(output.channels).zip(run) {
                    frame[target] += sample * level;
                }
            }
        }
    }
    super::report::line(engine, system, &handles, &mixes);
    for (output, mix) in outputs.iter().zip(&mixes) {
        write(args, output, mix)?;
    }
    for handle in &handles {
        if let Some(voice) = engine.voices.get_mut(handle) {
            let over = voice.kind == RackKind::Sampler && voice.sampler.finished();
            if voice.play == Play::Stopped || (voice.play == Play::Playing && over) {
                voice.play = Play::Empty;
            }
        }
    }
    Ok(0)
}

fn write(args: &dyn Args, output: &Output, mix: &[f32]) -> Result<(), RegistryError> {
    let bytes: Vec<u8> = match output.kind {
        PCM_I16 => mix
            .iter()
            .flat_map(|sample| {
                let scaled = (sample.clamp(-1.0, 1.0) * 32_768.0).round_ties_even();
                (scaled.clamp(-32_768.0, 32_767.0) as i16).to_le_bytes()
            })
            .collect(),
        PCM_F32 => mix.iter().flat_map(|sample| sample.to_le_bytes()).collect(),
        other => {
            return Err(refuse(format!(
                "{NAME}: a render buffer of type {other:#x}"
            )));
        }
    };
    if output.buffer == 0 || (bytes.len() as u64) > output.bytes {
        let shape = format!("{:#x} with {} bytes", output.buffer, output.bytes);
        return Err(refuse(format!("{NAME}: a render buffer at {shape}")));
    }
    args.write_memory(output.buffer, &bytes)
}

/// Renders one voice's grain: its own source, then every voice patched into it.
fn voice_grain(
    engine: &mut Engine,
    args: &dyn Args,
    handle: u64,
    grain: usize,
    rate: u32,
) -> Result<(), RegistryError> {
    let Some(voice) = engine
        .voices
        .get_mut(&handle)
        .filter(|voice| !voice.rendered)
    else {
        return Ok(());
    };
    (voice.rendered, voice.sounding) = (true, false);
    voice.samples.clear();
    voice.samples.resize(grain * voice.channels, 0.0);
    if voice.play != Play::Playing || voice.channels == 0 {
        return Ok(());
    }
    if voice.kind == RackKind::Sampler {
        voice.sounding = voice
            .sampler
            .produce(args, voice.channels, rate, &mut voice.samples)?;
    }
    let (rack, channels) = (voice.rack, voice.channels);
    let system = engine.racks.get(&rack).map_or(0, |rack| rack.system);
    for source in engine.voices_of(system) {
        let feeds = |ports: &[super::model::Port]| ports.iter().any(|port| port.target == handle);
        let patched = engine
            .voices
            .get(&source)
            .is_some_and(|from| feeds(&from.ports));
        if source == handle || !patched {
            continue;
        }
        voice_grain(engine, args, source, grain, rate)?;
        let Some(from) = engine.voices.get(&source).filter(|from| from.sounding) else {
            continue;
        };
        let mut added = vec![0.0f32; grain * channels];
        let mut any = false;
        for port in from.ports.iter().filter(|port| port.target == handle) {
            let matrix = port.matrix.and_then(|index| from.matrices.get(index));
            let matrix = matrix.filter(|matrix| !matrix.is_empty());
            for target in 0..channels {
                for channel in 0..from.channels {
                    let spread = match matrix {
                        Some(matrix) => matrix.get(target * from.channels + channel).copied(),
                        None => channel_map::level(from.channels, channel, channels, target),
                    };
                    let Some(spread) = spread else {
                        let widths = format!("{} channels into {channels}", from.channels);
                        return Err(refuse(format!("{NAME}: the default map of {widths}")));
                    };
                    let level = spread * port.volume;
                    let run = &from.samples[channel * grain..(channel + 1) * grain];
                    let out = &mut added[target * grain..(target + 1) * grain];
                    out.iter_mut()
                        .zip(run)
                        .for_each(|(out, sample)| *out += sample * level);
                }
            }
            any |= port.volume != 0.0;
        }
        if let Some(voice) = engine.voices.get_mut(&handle).filter(|_| any) {
            voice
                .samples
                .iter_mut()
                .zip(&added)
                .for_each(|(out, sample)| *out += sample);
            voice.sounding = true;
        }
    }
    Ok(())
}
