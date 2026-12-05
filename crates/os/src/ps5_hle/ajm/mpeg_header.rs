//! MPEG audio frame headers (ISO 11172-3, 13818-3 and MPEG 2.5): the frame's length, its
//! samples, rate and channels, from its four header bytes.

/// Kilobits a second: MPEG-1 layers I, II, III; MPEG-2/2.5 layer I, then II and III.
const BITRATES: [[u32; 15]; 5] = [
    [
        0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448,
    ],
    [
        0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384,
    ],
    [
        0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ],
    [
        0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256,
    ],
    [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
];
const RATES: [u32; 3] = [44_100, 48_000, 32_000];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Header {
    /// 1, 2 or 3.
    pub layer: u8,
    pub rate: u32,
    pub channels: u32,
    pub bitrate: u32,
    /// The whole frame, header included.
    pub length: usize,
    /// Samples a channel.
    pub samples: usize,
}

/// The header at the start of `bytes`; `None` when it is no valid header (free-format frames
/// included, whose length the header does not give).
pub(super) fn header(bytes: &[u8]) -> Option<Header> {
    let [0xff, second, third, fourth, ..] = *bytes else {
        return None;
    };
    if second & 0xe0 != 0xe0 {
        return None;
    }
    // 3: MPEG-1, 2: MPEG-2, 0: MPEG-2.5.
    let version = (second >> 3) & 3;
    let layer = match (second >> 1) & 3 {
        3 => 1,
        2 => 2,
        1 => 3,
        _ => return None,
    };
    let (bitrate_index, rate_index) = (usize::from(third >> 4), usize::from((third >> 2) & 3));
    if version == 1 || bitrate_index == 0 || bitrate_index == 15 || rate_index == 3 {
        return None;
    }
    let mpeg1 = version == 3;
    let table = match (mpeg1, layer) {
        (true, _) => usize::from(layer - 1),
        (false, 1) => 3,
        (false, _) => 4,
    };
    let bitrate = BITRATES[table][bitrate_index] * 1000;
    let rate = RATES[rate_index]
        >> if mpeg1 {
            0
        } else {
            1 + u32::from(version == 0)
        };
    let padding = usize::from(third & 2 != 0);
    let (length, samples) = match layer {
        1 => ((12 * bitrate / rate) as usize * 4 + padding * 4, 384),
        2 => ((144 * bitrate / rate) as usize + padding, 1152),
        _ if mpeg1 => ((144 * bitrate / rate) as usize + padding, 1152),
        _ => ((72 * bitrate / rate) as usize + padding, 576),
    };
    Some(Header {
        layer,
        rate,
        channels: if fourth >> 6 == 3 { 1 } else { 2 },
        bitrate,
        length,
        samples,
    })
}

#[cfg(test)]
mod tests {
    use super::header;

    #[test]
    fn lengths_rates_and_samples_of_each_version() {
        // MPEG-1 layer III, 128 kb/s, 44.1 kHz, joint stereo: 417 bytes.
        let frame = header(&[0xff, 0xfb, 0x90, 0x44]).expect("header");
        assert_eq!((frame.layer, frame.rate, frame.length), (3, 44_100, 417));
        assert_eq!((frame.samples, frame.channels), (1152, 2));
        // The same at 48 kHz, padded: 385 bytes (ffmpeg's LAME stream of the probe: 384).
        assert_eq!(header(&[0xff, 0xfb, 0x96, 0x64]).expect("h").length, 385);
        assert_eq!(header(&[0xff, 0xfb, 0x94, 0x64]).expect("h").length, 384);
        // MPEG-2 layer III, 64 kb/s, 24 kHz, mono: 576 samples, 192 bytes.
        let frame = header(&[0xff, 0xf3, 0x84, 0xc4]).expect("header");
        assert_eq!(
            (frame.rate, frame.samples, frame.length),
            (24_000, 576, 192)
        );
        assert_eq!(frame.channels, 1);
        // MPEG-2.5 at 8 kHz; layer I at 32 kHz with its 4-byte slot.
        assert_eq!(header(&[0xff, 0xe3, 0x18, 0x00]).expect("h").rate, 8_000);
        let layer1 = header(&[0xff, 0xff, 0x1a, 0x00]).expect("layer I");
        assert_eq!((layer1.layer, layer1.length, layer1.samples), (1, 52, 384));
        for refused in [
            [0xff, 0xfb, 0x00, 0],
            [0xff, 0xfb, 0xf0, 0],
            [0xff, 0xfb, 0x9c, 0],
        ] {
            assert_eq!(header(&refused), None, "{refused:02x?}");
        }
        assert_eq!(
            header(&[0xff, 0xeb, 0x90, 0]),
            None,
            "version 1 is reserved"
        );
        assert_eq!(header(&[0xff, 0xf9, 0x90, 0]), None, "layer 0 is reserved");
    }
}
