//! MP3 jobs, batch records and waits, instance flags, and the codes a job's result carries.

use super::{BUFFER, Fixture, INFO, INPUT, MP3_FRAME, OUT, PCM, RESULT};
use crate::ps5_hle::ajm::host::CodecKind;
use crate::ps5_hle::ajm::{Ajm, INVALID_BATCH, INVALID_FLAGS, JOB_CREATION};

fn mp3_frame(first_data: u8) -> Vec<u8> {
    let mut frame = vec![0; 384];
    frame[..4].copy_from_slice(&MP3_FRAME);
    frame[4] = first_data;
    frame
}

#[test]
fn mp3_jobs_wait_for_the_batch_then_decode_whole_frames() {
    let f = Fixture::new();
    let instance = f.instance(0, 2);
    assert_eq!(instance >> 14, 0);
    let input = [mp3_frame(1), mp3_frame(2), mp3_frame(3)[..100].to_vec()].concat();
    f.put(INPUT, &input);
    assert_eq!(f.call(Ajm::batch_initialize, &[BUFFER, 0x400, INFO]), 0);
    let decode = [INFO, instance, INPUT, input.len() as u64, PCM, 4 * 1152 * 4];
    assert_eq!(f.try_call(Ajm::job_decode, &decode, &[RESULT]).unwrap(), 0);
    assert_eq!(f.word(INFO + 8), 64, "a run record");
    assert_eq!(f.word(INFO + 0x18), BUFFER, "the last good job");
    assert_eq!(f.word(RESULT), 0, "nothing runs before the batch starts");
    assert!(f.host.0.lock().unwrap().is_empty());
    assert_eq!(f.start().unwrap(), 0);
    assert_eq!(f.host.0.lock().unwrap()[..], [(CodecKind::Mpeg, 2, 48_000)]);
    assert_eq!(f.word(RESULT), 0, "result and internal");
    let counts = f.word(RESULT + 8);
    assert_eq!(counts, (2 * 1152 * 4) << 32 | 768, "consumed, written");
    assert_eq!((f.word(RESULT + 16), f.word(RESULT + 24)), (2304, 2));
    // S16 of 1/256 and 2/256: 128 and 256.
    assert_eq!(f.word(PCM) & 0xffff, 128);
    assert_eq!(f.word(PCM + 1152 * 4) & 0xffff, 256);
    assert_eq!(f.word(PCM + 2 * 1152 * 4), 0, "the cut frame waits");
    let batch = f.word(OUT) as u32 as u64;
    assert_eq!(f.call(Ajm::batch_wait, &[1, batch, 0, 0]), 0);
    let again = f.call(Ajm::batch_wait, &[1, batch, 0, 0]);
    assert_eq!(again, INVALID_BATCH, "waited");
}

#[test]
fn records_that_do_not_fit_flags_and_refused_frames() {
    let f = Fixture::new();
    let encoding_3 = f.call(Ajm::instance_create, &[1, 0, 3 << 7, OUT]);
    assert_eq!(encoding_3, INVALID_FLAGS);
    let reserved = f.call(Ajm::instance_create, &[1, 0, 1 << 14, OUT]);
    assert_eq!(reserved, INVALID_FLAGS);
    let atrac9 = f.try_call(Ajm::instance_create, &[1, 1, 2, OUT], &[]);
    let stop = atrac9.expect_err("ATRAC9");
    assert!(stop.to_string().contains("ATRAC9"), "{stop}");
    let instance = f.instance(0, 2);
    assert_eq!(f.call(Ajm::batch_initialize, &[BUFFER, 100, INFO]), 0);
    assert_eq!(f.call(Ajm::job_clear, &[INFO, instance, 0]), 0);
    assert_eq!(f.call(Ajm::job_clear, &[INFO, instance, 0]), 0);
    let third = f.call(Ajm::job_clear, &[INFO, instance, 0]);
    assert_eq!(third, JOB_CREATION, "48 * 3 > 100");
    assert_eq!(f.call(Ajm::batch_initialize, &[BUFFER, 0x400, INFO]), 0);
    f.put(INPUT, &[[0x55; 7].to_vec(), mp3_frame(1)].concat());
    let decode = [INFO, instance, INPUT, 7 + 384, PCM, 1152 * 4 - 2];
    assert_eq!(f.try_call(Ajm::job_decode, &decode, &[RESULT]).unwrap(), 0);
    f.put(INPUT + 0x400, &mp3_frame(0xee));
    let refused = [INFO, instance, INPUT + 0x400, 384, PCM, 1152 * 4];
    let added = f.try_call(Ajm::job_decode, &refused, &[RESULT + 0x40]);
    assert_eq!(added.unwrap(), 0);
    assert_eq!(f.start().unwrap(), 0);
    assert_eq!(
        f.word(RESULT),
        0x10,
        "NOT_ENOUGH_ROOM: a frame is 1,152 * 4 bytes"
    );
    assert_eq!(
        f.word(RESULT + 8),
        7,
        "the bytes before the header are consumed"
    );
    assert_eq!(
        f.word(RESULT + 0x40),
        0x4000_0002,
        "CODEC_ERROR, INVALID_DATA"
    );
    assert_eq!(f.word(RESULT + 0x48), 384, "the refused frame is consumed");
}
