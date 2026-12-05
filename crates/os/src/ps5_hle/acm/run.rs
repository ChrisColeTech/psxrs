//! Running the jobs of a started batch over the title's memory: inputs read when the job runs
//! (as the DSP reads them), outputs written before the start returns. Memory a job cannot read
//! or write stops the run by name, as the console's DSP would fault there.

use super::dsp::{self, Transforms};
use super::guest;
use crate::{Args, RegistryError};

const NAME: &str = "sceAcmBatchStartBuffers";

/// A real forward transform of `n` points: each pair reads `n / 2` floats and writes `n / 2`
/// bins in `format`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Fft {
    pub n: usize,
    pub format: u32,
    pub pairs: Vec<(u64, u64)>,
}

/// One filter of a reverb: its block count, its bins' format, one block list a channel.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Filter {
    pub blocks: u32,
    pub format: u32,
    pub channels: Vec<u64>,
    pub gain: f32,
    /// Per output channel: the overlap carried to the next block, and the output block.
    pub overlap: Vec<u64>,
    pub output: Vec<u64>,
}

/// The convolution of the input ring against each filter, after the ring's newest block was
/// written by the job's transform (an `Fft` job before it).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Reverb {
    pub n: usize,
    pub format: u32,
    pub ring_blocks: u32,
    pub current: u32,
    pub available: u32,
    /// The ring of each input channel.
    pub history: Vec<u64>,
    pub filters: Vec<Filter>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Job {
    Fft(Fft),
    Reverb(Reverb),
}

fn fault(what: &str, address: u64) -> RegistryError {
    RegistryError::new(
        NAME,
        "job",
        format!("{what} at {address:#x} is not guest memory"),
    )
}

fn spectrum(
    args: &dyn Args,
    format: u32,
    address: u64,
    bins: usize,
) -> Result<Vec<dsp::Bin>, RegistryError> {
    let raw = guest::bytes(args, address, bins * dsp::bin_bytes(format))
        .ok_or_else(|| fault("a spectrum block", address))?;
    Ok(dsp::decode(format, &raw))
}

fn run_fft(args: &dyn Args, transforms: &mut Transforms, job: &Fft) -> Result<(), RegistryError> {
    for (input, output) in &job.pairs {
        let samples =
            guest::floats(args, *input, job.n / 2).ok_or_else(|| fault("an input", *input))?;
        let bins = transforms.forward(job.n, &samples);
        if args
            .write_memory(*output, &dsp::encode(job.format, &bins))
            .is_err()
        {
            return Err(fault("an output", *output));
        }
    }
    Ok(())
}

/// The output channel and filter channel pairs that input channel `channel` feeds: one filter
/// channel a channel, or a mono input through every filter channel, or one filter channel for
/// every input channel.
pub(super) fn routes(channel: usize, inputs: usize, filter_channels: usize) -> Vec<(usize, usize)> {
    if filter_channels == inputs {
        vec![(channel, channel)]
    } else if inputs == 1 {
        (0..filter_channels)
            .map(|filter| (filter, filter))
            .collect()
    } else {
        vec![(channel, 0)]
    }
}

fn run_reverb(
    args: &dyn Args,
    transforms: &mut Transforms,
    job: &Reverb,
) -> Result<(), RegistryError> {
    let block = job.n / 2;
    let slot = (block * dsp::bin_bytes(job.format)) as u64;
    for (channel, ring) in job.history.iter().enumerate() {
        let mut newest_first = Vec::new();
        for age in 0..job.available {
            let index = u64::from((job.current + age) % job.ring_blocks);
            newest_first.push(spectrum(args, job.format, ring + index * slot, block)?);
        }
        for filter in &job.filters {
            let filter_slot = (block * dsp::bin_bytes(filter.format)) as u64;
            let length = job.available.min(filter.blocks) as usize;
            for (output, filter_channel) in
                routes(channel, job.history.len(), filter.channels.len())
            {
                let mut sum = vec![(0.0, 0.0); block];
                for (age, x) in newest_first.iter().take(length).enumerate() {
                    let at = filter.channels[filter_channel] + age as u64 * filter_slot;
                    let h = spectrum(args, filter.format, at, block)?;
                    dsp::multiply_add(&mut sum, x, &h);
                }
                let samples = transforms.inverse(job.n, &sum);
                let (carried, out) = (filter.overlap[output], filter.output[output]);
                let tail = guest::floats(args, carried, block)
                    .ok_or_else(|| fault("an overlap", carried))?;
                let mixed: Vec<f32> = samples[..block]
                    .iter()
                    .zip(&tail)
                    .map(|(sample, tail)| filter.gain * (sample + tail))
                    .collect();
                if !guest::write_floats(args, out, &mixed) {
                    return Err(fault("an output block", out));
                }
                if !guest::write_floats(args, carried, &samples[block..]) {
                    return Err(fault("an overlap", carried));
                }
            }
        }
    }
    Ok(())
}

pub(super) fn run(
    args: &dyn Args,
    transforms: &mut Transforms,
    job: &Job,
) -> Result<(), RegistryError> {
    match job {
        Job::Fft(fft) => run_fft(args, transforms, fft),
        Job::Reverb(reverb) => run_reverb(args, transforms, reverb),
    }
}
