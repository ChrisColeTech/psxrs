//! The boundary between libSceAjm and the host's audio decoders: libSceAjm frames the title's
//! stream (MP3 frames, Opus packets) and hands one packet at a time to a host decoder, which
//! gives the packet's interleaved 32-bit float samples back. The Windows implementation is
//! `services/platform/audio_codec.rs` (Media Foundation); tests script their own.

use std::sync::Arc;

use crate::RegistryError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CodecKind {
    /// MPEG audio layers I to III; the packets are whole frames, header included.
    Mpeg,
    /// Opus packets (RFC 6716), without any container framing.
    Opus,
}

impl CodecKind {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Mpeg => "MPEG audio",
            Self::Opus => "Opus",
        }
    }
}

/// One stream's host decoder, fed in stream order.
pub(crate) trait PacketDecoder: Send {
    /// Decodes `packet`, whose decode is `samples` samples a channel, appending exactly those
    /// samples (interleaved) to `out`. A packet the decoder refuses is `Err` with its words.
    fn decode(&mut self, packet: &[u8], samples: usize, out: &mut Vec<f32>) -> Result<(), String>;
}

/// Opens host decoders.
pub(crate) trait CodecHost: Send + Sync {
    /// A decoder of `channels` channels at `rate` Hz; a host with none fails by name.
    fn open(
        &self,
        kind: CodecKind,
        channels: u32,
        rate: u32,
    ) -> Result<Box<dyn PacketDecoder>, RegistryError>;
}

/// This machine's decoders.
#[cfg(windows)]
pub(crate) fn host() -> Arc<dyn CodecHost> {
    crate::services::platform::codec_host()
}

/// No audio decoder exists for this host yet: opening one says so.
#[cfg(not(windows))]
pub(crate) fn host() -> Arc<dyn CodecHost> {
    struct NoHost;
    impl CodecHost for NoHost {
        fn open(
            &self,
            kind: CodecKind,
            _: u32,
            _: u32,
        ) -> Result<Box<dyn PacketDecoder>, RegistryError> {
            let reason = "only the Windows audio decoders exist";
            Err(RegistryError::new(
                "host audio decoder",
                kind.name(),
                reason,
            ))
        }
    }
    Arc::new(NoHost)
}
