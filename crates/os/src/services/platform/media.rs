//! Movies through Windows Media Foundation: a source reader over the file's bytes demuxes the
//! container and runs the system's decoders (H.264 to NV12, AAC to 16-bit PCM), one sample
//! per call, in presentation order. Whatever container or codec the reader refuses is
//! reported with its own message. The startup (COM per thread, Media Foundation once) also
//! serves the libSceVideodec decoder (`videodec_windows.rs`).

use std::sync::{Arc, OnceLock};

use windows::Win32::Media::MediaFoundation::{
    IMFSourceReader, MF_E_INVALIDSTREAMNUMBER, MF_PD_DURATION, MF_SOURCE_READER_ALL_STREAMS,
    MF_SOURCE_READER_MEDIASOURCE, MF_VERSION, MFCreateMFByteStreamOnStream,
    MFCreateSourceReaderFromByteStream, MFSTARTUP_FULL, MFStartup,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::UI::Shell::SHCreateMemStream;

use super::media_reader::Reader;
use super::media_types::{failed, milliseconds, stream};
use crate::RegistryError;
use crate::av_player::{MediaDecoder, MediaHost, MediaStream, OpenError};

/// A source reader's stream count is small; the search for its end stops here.
const STREAM_LIMIT: u32 = 64;

/// COM on this thread (the multithreaded apartment) and Media Foundation for the process.
pub(super) fn startup() -> Result<(), RegistryError> {
    thread_local! { static COM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
    COM.with(|ready| {
        if !ready.get() {
            // SAFETY: no reserved pointer; a thread already in an apartment keeps its own,
            // which the free-threaded objects used here accept, so the result is not needed.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            ready.set(true);
        }
    });
    static STARTED: OnceLock<Result<(), String>> = OnceLock::new();
    STARTED
        .get_or_init(|| {
            // SAFETY: a plain call; Media Foundation stays started for the process's life.
            unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) }.map_err(|error| error.message())
        })
        .clone()
        .map_err(|detail| RegistryError::new("host movie decoder", "MFStartup", detail))
}

/// The movie's length, which Media Foundation keeps for the whole presentation.
fn duration(reader: &IMFSourceReader) -> u64 {
    // SAFETY: `reader` is a live interface; the call returns an owned value.
    let value = unsafe {
        reader.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)
    };
    let ticks = value.ok().and_then(|value| u64::try_from(&value).ok());
    milliseconds(ticks.unwrap_or(0).min(i64::MAX as u64).cast_signed())
}

fn streams(reader: &IMFSourceReader) -> Result<Vec<MediaStream>, RegistryError> {
    let duration = duration(reader);
    let mut found = Vec::new();
    for index in 0..STREAM_LIMIT {
        // SAFETY: `reader` is a live interface; an index past the last stream is an error.
        match unsafe { reader.GetNativeMediaType(index, 0) } {
            Ok(native) => found.push(stream(&native, duration)),
            Err(error) if error.code() == MF_E_INVALIDSTREAMNUMBER => break,
            Err(error) => return Err(failed("GetNativeMediaType", &error)),
        }
    }
    Ok(found)
}

struct MediaFoundation;

impl MediaHost for MediaFoundation {
    fn open(&self, bytes: Vec<u8>) -> Result<Box<dyn MediaDecoder>, OpenError> {
        startup().map_err(OpenError::Host)?;
        // SAFETY: the stream copies `bytes` before the call returns.
        let memory = unsafe { SHCreateMemStream(Some(&bytes)) }.ok_or_else(|| {
            let detail = format!("no stream for {} bytes", bytes.len());
            OpenError::Host(RegistryError::new(
                "host movie decoder",
                "SHCreateMemStream",
                detail,
            ))
        })?;
        drop(bytes);
        // SAFETY: `memory` is a live stream; the byte stream holds its own reference.
        let source = unsafe { MFCreateMFByteStreamOnStream(&memory) }
            .map_err(|error| OpenError::Host(failed("MFCreateMFByteStreamOnStream", &error)))?;
        // SAFETY: `source` is a live byte stream; no attributes are passed.
        let reader = unsafe { MFCreateSourceReaderFromByteStream(&source, None) }
            .map_err(|error| OpenError::Unsupported(error.message()))?;
        let streams = streams(&reader).map_err(OpenError::Host)?;
        // SAFETY: `reader` is a live interface; every stream starts unselected.
        unsafe { reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false) }
            .map_err(|error| OpenError::Host(failed("SetStreamSelection", &error)))?;
        Ok(Box::new(Reader::new(reader, streams)))
    }
}

/// This machine's movie decoders.
pub(crate) fn host() -> Arc<dyn MediaHost> {
    Arc::new(MediaFoundation)
}
