//! An MP4 track's edit list: the part of the track's own timeline that is the movie. Encoders
//! that reorder pictures shift every composition time by a picture or two and say so here,
//! and may leave a last sample outside the edit. Media Foundation hands out the track's own
//! times and every sample; a player that applies the edit starts at 0 and shows only what
//! the edit covers (as the FFmpeg demuxer behind the reference does).
//! ISO/IEC 14496-12: boxes are a 32-bit size (1: a 64-bit size follows) and a type; `mvhd`
//! and `mdhd` carry a timescale, `elst` entries a duration (movie timescale) and a media
//! time (track timescale, -1 for an empty edit).

use super::media::StreamKind;

/// The part of a track that is shown, in the track's own microseconds (a sample whose time
/// is the edit's end is outside it, which milliseconds would not tell apart).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Edit {
    pub start_us: u64,
    pub end_us: u64,
}

impl Edit {
    /// The movie time of the track time `us`; None outside the edit.
    pub(crate) fn movie_us(&self, us: u64) -> Option<u64> {
        (self.start_us..self.end_us)
            .contains(&us)
            .then(|| us - self.start_us)
    }
}

/// One track of the file: what it carries and its shown part (None without a single edit).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Track {
    pub kind: StreamKind,
    pub edit: Option<Edit>,
}

const MICROSECONDS: u64 = 1_000_000;

fn number(bytes: &[u8], at: usize, width: usize) -> Option<u64> {
    let field = bytes.get(at..at + width)?;
    Some(
        field
            .iter()
            .fold(0, |value, byte| value << 8 | u64::from(*byte)),
    )
}

/// The payloads of the boxes of type `kind` directly inside `bytes`.
fn boxes<'a>(bytes: &'a [u8], kind: &[u8; 4]) -> Vec<&'a [u8]> {
    let (mut at, mut found) = (0usize, Vec::new());
    while let (Some(size), Some(name)) = (number(bytes, at, 4), bytes.get(at + 4..at + 8)) {
        let (header, size) = match size {
            0 => (8, (bytes.len() - at) as u64),
            1 => (16, number(bytes, at + 8, 8).unwrap_or(0)),
            size => (8, size),
        };
        let end = at.saturating_add(usize::try_from(size).unwrap_or(usize::MAX));
        if size < header as u64 || end > bytes.len() {
            break;
        }
        if name == kind {
            found.push(&bytes[at + header..end]);
        }
        at = end;
    }
    found
}

/// The timescale of an `mvhd` or `mdhd` payload: after two times of 4 or (version 1) 8 bytes.
fn timescale(header: &[u8]) -> Option<u64> {
    let at = if *header.first()? == 1 { 20 } else { 12 };
    number(header, at, 4).filter(|scale| *scale > 0)
}

/// The one shown part an `elst` payload names; None for no entry, or more than one.
fn edit(list: &[u8], movie_scale: u64, track_scale: u64) -> Option<Edit> {
    let wide = *list.first()? == 1;
    let (width, entry) = if wide { (8, 20) } else { (4, 12) };
    let mut shown = None;
    for index in 0..number(list, 4, 4)? as usize {
        let at = 8 + index * entry;
        let duration = number(list, at, width)?;
        let media_time = number(list, at + width, width)?;
        let empty = media_time == if wide { u64::MAX } else { u64::from(u32::MAX) };
        if empty {
            continue;
        }
        if shown.is_some() {
            return None;
        }
        let start_us = media_time.saturating_mul(MICROSECONDS) / track_scale;
        let end_us = match duration {
            0 => u64::MAX,
            duration => start_us + duration.saturating_mul(MICROSECONDS) / movie_scale,
        };
        shown = Some(Edit { start_us, end_us });
    }
    shown
}

/// Each track's edit, in the file's track order; None for a track without a single edit.
/// A file that is not an MP4 has no tracks.
pub(crate) fn tracks(file: &[u8]) -> Vec<Track> {
    let Some(movie) = boxes(file, b"moov").first().copied() else {
        return Vec::new();
    };
    let movie_scale = boxes(movie, b"mvhd")
        .first()
        .and_then(|header| timescale(header));
    let track = |track: &[u8]| {
        let media = boxes(track, b"mdia").first().copied();
        let part = |kind: &[u8; 4]| boxes(media?, kind).first().copied();
        // a handler box: version and flags, a reserved word, then the handler's type
        let kind = match part(b"hdlr").and_then(|handler| handler.get(8..12)) {
            Some(b"vide") => StreamKind::Video,
            Some(b"soun") => StreamKind::Audio,
            _ => StreamKind::Other,
        };
        let edit = || {
            let track_scale = timescale(part(b"mdhd")?)?;
            let edits = boxes(track, b"edts").first().copied()?;
            edit(boxes(edits, b"elst").first()?, movie_scale?, track_scale)
        };
        Track { kind, edit: edit() }
    };
    boxes(movie, b"trak").into_iter().map(track).collect()
}

#[cfg(test)]
mod tests {
    use super::{Edit, StreamKind, Track, tracks};

    fn boxed(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut bytes = (payload.len() as u32 + 8).to_be_bytes().to_vec();
        bytes.extend_from_slice(kind);
        bytes.extend_from_slice(payload);
        bytes
    }

    fn header(scale: u32) -> Vec<u8> {
        let mut bytes = vec![0u8; 12];
        bytes.extend_from_slice(&scale.to_be_bytes());
        bytes
    }

    fn track(handler: &[u8; 4], scale: u32, entries: &[(u32, u32)]) -> Vec<u8> {
        let mut list = (entries.len() as u32).to_be_bytes().to_vec();
        list.splice(0..0, [0u8; 4]);
        for (duration, media_time) in entries {
            list.extend_from_slice(&duration.to_be_bytes());
            list.extend_from_slice(&media_time.to_be_bytes());
            list.extend_from_slice(&[0, 1, 0, 0]);
        }
        let mut media = boxed(b"mdhd", &header(scale));
        media.extend(boxed(b"hdlr", &[&[0u8; 8][..], handler].concat()));
        let mut body = boxed(b"edts", &boxed(b"elst", &list));
        body.extend(boxed(b"mdia", &media));
        boxed(b"trak", &body)
    }

    /// A reordering encoder's edit (skip one picture's time, show 93 pictures), a track
    /// with an empty edit before its one shown part, a track with two parts, and no MP4.
    #[test]
    fn a_tracks_single_edit_is_its_shown_part() {
        let mut movie = boxed(b"mvhd", &header(1000));
        movie.extend(track(b"vide", 30_000, &[(3100, 1000)]));
        movie.extend(track(b"soun", 48_000, &[(500, u32::MAX), (2000, 1024)]));
        movie.extend(track(b"text", 30_000, &[(10, 0), (10, 600)]));
        movie.extend(boxed(
            b"trak",
            &boxed(b"mdia", &boxed(b"mdhd", &header(90_000))),
        ));
        let mut file = boxed(b"ftyp", b"mp42");
        file.extend(boxed(b"moov", &movie));
        let shown = Edit {
            start_us: 33_333,
            end_us: 3_133_333,
        };
        let audio = Edit {
            start_us: 21_333,
            end_us: 2_021_333,
        };
        let found = tracks(&file);
        let kinds: Vec<StreamKind> = found.iter().map(|track| track.kind).collect();
        let [video, sound, other] = [StreamKind::Video, StreamKind::Audio, StreamKind::Other];
        assert_eq!(kinds, [video, sound, other, other]);
        let edits: Vec<Option<Edit>> = found.iter().map(|track: &Track| track.edit).collect();
        assert_eq!(edits, [Some(shown), Some(audio), None, None]);
        assert_eq!(shown.movie_us(33_333), Some(0));
        let outside = [shown.movie_us(33_332), shown.movie_us(3_133_333)];
        assert_eq!(outside, [None, None], "the edit's end is outside it");
        assert!(tracks(b"CRID not an MP4 at all").is_empty());
        assert!(tracks(&[0, 0, 0, 1, b'm', b'o', b'o', b'v']).is_empty());
    }
}
