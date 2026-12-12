//! Media Foundation's H.264 decoder transform for libSceVideodec: opened for Annex-B input and
//! NV12 output, fed one access unit per sample, and asked for what it has ready. The sample
//! time carries the caller's key through the decoder to the picture it belongs to.

use std::mem::ManuallyDrop;

use windows::Win32::Media::MediaFoundation::{
    CLSID_MSH264DecoderMFT, IMFSample, IMFTransform, MF_E_NOTACCEPTING,
    MF_E_TRANSFORM_NEED_MORE_INPUT, MF_E_TRANSFORM_STREAM_CHANGE, MF_LOW_LATENCY, MF_MT_FRAME_SIZE,
    MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MFCreateMediaType, MFMediaType_Video,
    MFT_MESSAGE_COMMAND_DRAIN, MFT_MESSAGE_COMMAND_FLUSH, MFT_MESSAGE_NOTIFY_BEGIN_STREAMING,
    MFT_MESSAGE_NOTIFY_START_OF_STREAM, MFT_MESSAGE_TYPE, MFT_OUTPUT_DATA_BUFFER,
    MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES, MFT_OUTPUT_STREAM_PROVIDES_SAMPLES, MFVideoFormat_H264,
    MFVideoFormat_NV12,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};

use super::super::media_types::{Shape, failed};
use super::videodec_windows_samples::{empty_sample, unit_sample};
use crate::RegistryError;

/// The decoder offers a handful of output types; the search for NV12 stops here.
const TYPE_LIMIT: u32 = 64;

pub(super) struct Mft {
    transform: IMFTransform,
    /// The current output's layout, and the bytes of a sample the caller must supply (0 when
    /// the transform provides its own).
    pub(super) shape: Option<Shape>,
    sample_bytes: u32,
}

impl Mft {
    /// The decoder, its input H.264 of at most `width` by `height` (0: unknown), its output NV12.
    pub(super) fn open(width: u32, height: u32) -> Result<Self, RegistryError> {
        // SAFETY: a plain call returning an owned interface.
        let transform: IMFTransform =
            unsafe { CoCreateInstance(&CLSID_MSH264DecoderMFT, None, CLSCTX_INPROC_SERVER) }
                .map_err(|error| failed("CoCreateInstance(H.264 decoder)", &error))?;
        // Without low latency the decoder holds a whole DPB of pictures (all 8 of the test
        // stream until the flush); with it, each picture leaves at its display turn.
        // SAFETY: `transform` is a live interface; the call returns its attribute store.
        unsafe {
            let attributes = transform
                .GetAttributes()
                .map_err(|error| failed("IMFTransform::GetAttributes", &error))?;
            attributes
                .SetUINT32(&MF_LOW_LATENCY, 1)
                .map_err(|error| failed("MF_LOW_LATENCY", &error))?;
        }
        // SAFETY: a plain call returning a new, owned media type.
        let input = unsafe { MFCreateMediaType() }.map_err(|e| failed("MFCreateMediaType", &e))?;
        let set = |error: windows::core::Error| failed("IMFMediaType::Set", &error);
        // SAFETY: `input` and `transform` are live interfaces; the keys are valid GUIDs.
        unsafe {
            input
                .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                .map_err(set)?;
            input
                .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)
                .map_err(set)?;
            if width > 0 && height > 0 {
                let size = (u64::from(width) << 32) | u64::from(height);
                input.SetUINT64(&MF_MT_FRAME_SIZE, size).map_err(set)?;
            }
            transform
                .SetInputType(0, &input, 0)
                .map_err(|error| failed("SetInputType(H.264)", &error))?;
        }
        let mut mft = Self {
            transform,
            shape: None,
            sample_bytes: 0,
        };
        mft.choose_output()?;
        mft.message(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING)?;
        mft.message(MFT_MESSAGE_NOTIFY_START_OF_STREAM)?;
        Ok(mft)
    }

    fn message(&self, message: MFT_MESSAGE_TYPE) -> Result<(), RegistryError> {
        // SAFETY: `transform` is a live interface; these messages take no parameter.
        unsafe { self.transform.ProcessMessage(message, 0) }
            .map_err(|error| failed("ProcessMessage", &error))
    }

    pub(super) fn drain(&self) -> Result<(), RegistryError> {
        self.message(MFT_MESSAGE_COMMAND_DRAIN)
    }

    pub(super) fn discard(&self) -> Result<(), RegistryError> {
        self.message(MFT_MESSAGE_COMMAND_FLUSH)
    }

    /// NV12 among the output types the decoder offers now; its layout and sample size.
    fn choose_output(&mut self) -> Result<(), RegistryError> {
        for index in 0..TYPE_LIMIT {
            // SAFETY: `transform` is a live interface; an index past the last type fails.
            let Ok(offered) = (unsafe { self.transform.GetOutputAvailableType(0, index) }) else {
                break;
            };
            // SAFETY: `offered` is a live media type.
            let subtype = unsafe { offered.GetGUID(&MF_MT_SUBTYPE) }.ok();
            if subtype != Some(MFVideoFormat_NV12) {
                continue;
            }
            // SAFETY: `transform` and `offered` are live interfaces.
            unsafe { self.transform.SetOutputType(0, &offered, 0) }
                .map_err(|error| failed("SetOutputType(NV12)", &error))?;
            // SAFETY: as above; the call returns a plain struct.
            let info = unsafe { self.transform.GetOutputStreamInfo(0) }
                .map_err(|error| failed("GetOutputStreamInfo", &error))?;
            let provides =
                MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0;
            let provides = info.dwFlags & provides as u32 != 0;
            self.sample_bytes = if provides { 0 } else { info.cbSize.max(1) };
            // The layout is known only once a sequence header has been read.
            self.shape = Shape::of(&offered).ok();
            return Ok(());
        }
        let detail = "the H.264 decoder offers no NV12 output";
        Err(RegistryError::new(
            "host video decoder",
            "output type",
            detail,
        ))
    }

    /// One access unit, its sample time `time`. False when the decoder has output to hand
    /// back first.
    pub(super) fn input(&self, au: &[u8], time: i64) -> Result<bool, RegistryError> {
        let sample = unit_sample(au, time)?;
        // SAFETY: `transform` and `sample` are live interfaces.
        match unsafe { self.transform.ProcessInput(0, &sample, 0) } {
            Ok(()) => Ok(true),
            Err(error) if error.code() == MF_E_NOTACCEPTING => Ok(false),
            Err(error) => Err(failed("ProcessInput", &error)),
        }
    }

    /// The next decoded picture and its sample time; None when the decoder needs more input
    /// (or, draining, has given everything back).
    pub(super) fn output(&mut self) -> Result<Option<(IMFSample, i64)>, RegistryError> {
        loop {
            let supplied = match self.sample_bytes {
                0 => None,
                bytes => Some(empty_sample(bytes)?),
            };
            let mut buffers = [MFT_OUTPUT_DATA_BUFFER {
                dwStreamID: 0,
                pSample: ManuallyDrop::new(supplied),
                dwStatus: 0,
                pEvents: ManuallyDrop::new(None),
            }];
            let mut status = 0u32;
            // SAFETY: `transform` is live; `buffers` is one valid entry and `status` writable.
            let result = unsafe { self.transform.ProcessOutput(0, &mut buffers, &mut status) };
            let [buffer] = buffers;
            // The entry's references are ours to release: the sample (ours or the decoder's)
            // and any events.
            let sample = ManuallyDrop::into_inner(buffer.pSample);
            drop(ManuallyDrop::into_inner(buffer.pEvents));
            match result {
                Ok(()) => {
                    let Some(sample) = sample else { continue };
                    // SAFETY: `sample` is a live interface.
                    let time = unsafe { sample.GetSampleTime() }
                        .map_err(|error| failed("GetSampleTime", &error))?;
                    return Ok(Some((sample, time)));
                }
                Err(error) if error.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(None),
                Err(error) if error.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                    self.choose_output()?;
                }
                Err(error) => return Err(failed("ProcessOutput", &error)),
            }
        }
    }
}
