use super::*;
use crate::audio_out::audio_out2::format::{Layout, layout};

fn floats(values: &[f32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

const STEREO_FLOAT: Layout = Layout {
    channels: 2,
    float: true,
};
const MONO_S16: Layout = Layout {
    channels: 1,
    float: false,
};

#[test]
fn a_stereo_bed_keeps_its_sides_and_its_gains() {
    let mut mix = Mix::new(2);
    mix.add_bed(STEREO_FLOAT, &floats(&[0.5, -0.25, 1.0, 0.0]), &[1.0, 2.0]);
    assert_eq!(mix.to_pcm(), vec![16_383, -16_383, 32_767, 0]);
}

#[test]
fn an_eight_channel_bed_folds_centre_and_surrounds_at_half_power_and_drops_the_lfe() {
    let mut mix = Mix::new(1);
    let frame = [0.0, 0.0, 0.5, 1.0, 0.5, 0.0, 0.0, 0.0];
    mix.add_bed(
        layout(0, 0x0800).expect("8 float"),
        &floats(&frame),
        &[1.0; 8],
    );
    let pcm = mix.to_pcm();
    let expected = |level: f32| (level * HALF * 32_767.0) as i16;
    assert!((pcm[0] - expected(1.0)).abs() <= 1, "C + Ls: {}", pcm[0]);
    assert!(
        (pcm[1] - expected(0.5)).abs() <= 1,
        "C alone, no LFE: {}",
        pcm[1]
    );
}

#[test]
fn objects_centre_or_decode_their_left_right_component() {
    let one = i16::MAX.to_le_bytes().to_vec();
    let mut mix = Mix::new(1);
    mix.add_object(MONO_S16, &one, 1.0, PLAIN);
    let centred = mix.to_pcm();
    assert_eq!(centred[0], centred[1]);
    assert!((f32::from(centred[0]) / 32_767.0 - HALF).abs() < 1e-3);
    let mut mix = Mix::new(1);
    mix.add_object(MONO_S16, &one, 0.5, ACN_Y);
    let pcm = mix.to_pcm();
    assert_eq!(pcm[0], -pcm[1], "Y is left minus right");
    assert_eq!(object_pan(3), (0.0, 0.0), "X has no left-right part");
    assert_eq!(object_pan(FUMA_W), (1.0, 1.0));
    assert!(valid_ambisonics(15) && valid_ambisonics(99) && !valid_ambisonics(16));
}

#[test]
fn the_sum_clamps_and_a_nan_is_silence() {
    let mut mix = Mix::new(2);
    mix.add_bed(
        STEREO_FLOAT,
        &floats(&[2.0, -3.0, f32::NAN, 0.0]),
        &[1.0, 1.0],
    );
    assert_eq!(mix.to_pcm(), vec![32_767, -32_767, 0, 0]);
}

#[test]
fn layouts_follow_the_data_format_bits() {
    let main = |format| layout(0, format);
    let stereo_s16 = Layout {
        channels: 2,
        float: false,
    };
    assert_eq!(main(0x0001), Ok(stereo_s16), "0 channels is stereo");
    assert_eq!(main(0x0100).map(|l| l.channels), Ok(1));
    assert_eq!(main(0x0c00).map(|l| l.channels), Ok(12));
    assert_eq!(
        main(0x0600),
        Err(crate::audio_out::audio_out2::UNSUPPORTED_FORMAT),
        "MAIN takes no 5.1"
    );
    assert_eq!(
        layout(1, 0x0600).map(|l| l.channels),
        Ok(6),
        "a BGM bed does"
    );
    assert_eq!(
        main(0x0280),
        Err(crate::audio_out::audio_out2::INVALID_PARAM),
        "std order needs 8"
    );
    assert_eq!(
        main(0x0002),
        Err(crate::audio_out::audio_out2::UNSUPPORTED_FORMAT),
        "sample type 2"
    );
    assert_eq!(main(0x0880).map(|l| l.channels), Ok(8));
}
