#![allow(clippy::expect_used)]

//! The machine's own decoders (opt-in: `PSXRS_HOST_CODECS=1`; Media Foundation and both
//! transforms must be there): every packet gives exactly its samples, the MP3 transform's
//! first frame included, and silence decodes to silence.

use crate::ps5_hle::ajm::host::{CodecKind, PacketDecoder};

fn wanted() -> bool {
    std::env::var_os("PSXRS_HOST_CODECS").is_some()
}

fn run(decoder: &mut dyn PacketDecoder, packet: &[u8], samples: usize) -> Vec<f32> {
    let mut out = Vec::new();
    decoder
        .decode(packet, samples, &mut out)
        .expect("the packet decodes");
    out
}

#[test]
fn mpeg_frames_give_their_samples_from_the_first() {
    if !wanted() {
        return;
    }
    let mut decoder = super::audio_codec::host()
        .open(CodecKind::Mpeg, 2, 48_000)
        .expect("the MP3 transform");
    // MPEG-1 layer III, 128 kb/s, 48 kHz, stereo, silent: 384 bytes.
    let mut frame = vec![0; 384];
    frame[..4].copy_from_slice(&[0xff, 0xfb, 0x94, 0x64]);
    for index in 0..4 {
        let out = run(decoder.as_mut(), &frame, 1152);
        assert_eq!(out.len(), 2304, "frame {index}");
        assert!(
            out.iter().all(|sample| sample.abs() < 1e-4),
            "frame {index}"
        );
    }
}

#[test]
fn opus_packets_give_their_samples() {
    if !wanted() {
        return;
    }
    let mut decoder = super::audio_codec::host()
        .open(CodecKind::Opus, 2, 48_000)
        .expect("the Opus transform");
    // libopus's 20 ms stereo silence (TOC config 31, code 0).
    for index in 0..4 {
        let out = run(decoder.as_mut(), &[0xfc, 0xff, 0xfe], 960);
        assert_eq!(out.len(), 1920, "packet {index}");
        assert!(
            out.iter().all(|sample| sample.abs() < 1e-4),
            "packet {index}"
        );
    }
    let mut refused = Vec::new();
    let result = decoder.decode(&[0xfc, 0xff, 0xfe], 480, &mut refused);
    assert!(result.is_err(), "a count that is not the packet's is said");
}
