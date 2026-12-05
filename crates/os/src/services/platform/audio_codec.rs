//! libSceAjm's decoders through Media Foundation transforms, created by class: the `MP3
//! Decoder MFT` and the `Microsoft Opus Audio Decoder MFT`, each asked for 32-bit float.
//!
//! Measured on this machine (GTA6.md, batch 9's probe): the Opus transform takes the channel
//! count and 48 kHz with no codec data and gives each packet's samples at once. The MP3
//! transform holds its first frame and drops the decoder's first 528 samples; a silent frame
//! of the stream's own header fed first takes that hold, so after it and the first frame the
//! last frame's worth of output is the first frame, and each frame after gives its own.

use std::mem::ManuallyDrop;
use std::sync::Arc;

use windows::Win32::Media::MediaFoundation::{
    IMFSample, IMFTransform, MF_E_TRANSFORM_NEED_MORE_INPUT, MF_MT_AUDIO_NUM_CHANNELS,
    MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MFAudioFormat_Float,
    MFAudioFormat_MP3, MFAudioFormat_Opus, MFCreateMediaType, MFCreateMemoryBuffer, MFCreateSample,
    MFMediaType_Audio, MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, MFT_OUTPUT_DATA_BUFFER,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::GUID;

use super::audio_codec_buffers::{read_floats, sample_of, silent_frame};
use crate::RegistryError;
use crate::ps5_hle::ajm::host::{CodecHost, CodecKind, PacketDecoder};

const MP3_DECODER: GUID = GUID::from_u128(0xbbeea841_0a63_4f52_a7ab_a9b3a84ed38a);
const OPUS_DECODER: GUID = GUID::from_u128(0x63e17c10_2d43_4c42_8fe3_8d8b63e46a6a);
/// The output types a transform offers are few; the search stops here.
const TYPE_LIMIT: u32 = 16;
/// The least output buffer; a transform asks for more in its stream information (the Opus
/// one: 512 KiB, and less is "too small").
const OUTPUT_BYTES: u32 = 1 << 16;

fn failed(call: &'static str, error: &windows::core::Error) -> RegistryError {
    RegistryError::new("host audio decoder", call, error.message())
}

struct Transform {
    transform: IMFTransform,
    kind: CodecKind,
    channels: usize,
    /// MPEG: the silent frame has gone in.
    primed: bool,
    /// Bytes of each output buffer given to the transform.
    output_bytes: u32,
}

// SAFETY: both decoders are free-threaded in-process objects created in the multithreaded
// apartment; the instance that owns this value uses it from one thread at a time, under its
// lock.
unsafe impl Send for Transform {}

fn open(kind: CodecKind, channels: u32, rate: u32) -> Result<Transform, RegistryError> {
    super::media::startup()?;
    let (class, subtype) = match kind {
        CodecKind::Mpeg => (MP3_DECODER, MFAudioFormat_MP3),
        CodecKind::Opus => (OPUS_DECODER, MFAudioFormat_Opus),
    };
    // SAFETY: plain calls on live interfaces; every result is checked.
    unsafe {
        let transform: IMFTransform = CoCreateInstance(&class, None, CLSCTX_INPROC_SERVER)
            .map_err(|error| failed("CoCreateInstance", &error))?;
        let input = MFCreateMediaType().map_err(|error| failed("MFCreateMediaType", &error))?;
        input
            .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)
            .and_then(|()| input.SetGUID(&MF_MT_SUBTYPE, &subtype))
            .and_then(|()| input.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, channels))
            .and_then(|()| input.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate))
            .map_err(|error| failed("IMFMediaType::SetGUID", &error))?;
        transform
            .SetInputType(0, &input, 0)
            .map_err(|error| failed("IMFTransform::SetInputType", &error))?;
        let mut chosen = None;
        for index in 0..TYPE_LIMIT {
            let Ok(offered) = transform.GetOutputAvailableType(0, index) else {
                break;
            };
            if offered.GetGUID(&MF_MT_SUBTYPE).ok() == Some(MFAudioFormat_Float) {
                chosen = Some(offered);
                break;
            }
        }
        let output = chosen.ok_or_else(|| {
            let detail = format!("no 32-bit float output for {}", kind.name());
            RegistryError::new("host audio decoder", "GetOutputAvailableType", detail)
        })?;
        transform
            .SetOutputType(0, &output, 0)
            .map_err(|error| failed("IMFTransform::SetOutputType", &error))?;
        transform
            .ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)
            .map_err(|error| failed("IMFTransform::ProcessMessage", &error))?;
        let information = transform
            .GetOutputStreamInfo(0)
            .map_err(|error| failed("IMFTransform::GetOutputStreamInfo", &error))?;
        Ok(Transform {
            transform,
            kind,
            channels: channels as usize,
            primed: false,
            output_bytes: information.cbSize.max(OUTPUT_BYTES),
        })
    }
}

impl Transform {
    fn feed(&self, packet: &[u8]) -> Result<(), String> {
        let sample = sample_of(packet)?;
        // SAFETY: `sample` holds a filled buffer; the transform takes its own reference.
        unsafe { self.transform.ProcessInput(0, &sample, 0) }.map_err(|error| error.message())
    }

    /// Every sample the transform has ready.
    fn pull(&self, out: &mut Vec<f32>) -> Result<(), String> {
        loop {
            // SAFETY: a new sample with one empty buffer for the transform to fill.
            let given: IMFSample = unsafe {
                let sample = MFCreateSample().map_err(|error| error.message())?;
                let buffer =
                    MFCreateMemoryBuffer(self.output_bytes).map_err(|error| error.message())?;
                sample.AddBuffer(&buffer).map_err(|error| error.message())?;
                sample
            };
            let mut buffers = [MFT_OUTPUT_DATA_BUFFER {
                dwStreamID: 0,
                pSample: ManuallyDrop::new(Some(given)),
                dwStatus: 0,
                pEvents: ManuallyDrop::new(None),
            }];
            let mut status = 0;
            // SAFETY: one output buffer for stream 0; the sample and events taken back below
            // are released once.
            let result = unsafe { self.transform.ProcessOutput(0, &mut buffers, &mut status) };
            // SAFETY: each field is taken exactly once.
            let (sample, _events) = unsafe {
                (
                    ManuallyDrop::take(&mut buffers[0].pSample),
                    ManuallyDrop::take(&mut buffers[0].pEvents),
                )
            };
            match result {
                Ok(()) => read_floats(sample.as_ref(), out)?,
                Err(error) if error.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(()),
                Err(error) => return Err(error.message()),
            }
        }
    }
}

impl PacketDecoder for Transform {
    fn decode(&mut self, packet: &[u8], samples: usize, out: &mut Vec<f32>) -> Result<(), String> {
        let start = out.len();
        let wanted = samples * self.channels;
        if self.kind == CodecKind::Mpeg && !self.primed {
            // The transform takes one input until its output is asked for.
            self.feed(&silent_frame(packet)?)?;
            self.pull(out)?;
            self.primed = true;
            self.feed(packet)?;
            self.pull(out)?;
            let given = out.len() - start;
            if given < wanted {
                return Err(format!("the first frame gave {given} of {wanted} samples"));
            }
            out.drain(start..start + given - wanted);
            return Ok(());
        }
        self.feed(packet)?;
        self.pull(out)?;
        let given = out.len() - start;
        if given != wanted {
            out.truncate(start);
            return Err(format!("{given} samples for a packet of {wanted}"));
        }
        Ok(())
    }
}

struct MediaFoundation;

impl CodecHost for MediaFoundation {
    fn open(
        &self,
        kind: CodecKind,
        channels: u32,
        rate: u32,
    ) -> Result<Box<dyn PacketDecoder>, RegistryError> {
        Ok(Box::new(open(kind, channels, rate)?))
    }
}

pub(super) fn host() -> Arc<dyn CodecHost> {
    Arc::new(MediaFoundation)
}
