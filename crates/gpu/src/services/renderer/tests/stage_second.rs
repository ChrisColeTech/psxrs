#![allow(clippy::expect_used)]

//! Differential against the original vector reads, including side effects and errors.
use std::sync::Mutex;

use os::{GuestAccess, RegistryError};
use shader::{ImageResource, ImageShape, ResourcePlan, SamplerResource, ValueId};

use super::*;
use crate::services::renderer::degamma::bindings;

#[path = "stage_second_speed.rs"]
mod speed;

const FORCE: u32 = 1 << 20;

fn original(module: &Module, user: &[u32], memory: &dyn GuestAccess) -> Result<Numbered, Error> {
    let mut numbers = Vec::new();
    for image in &module.resources.images {
        let words = words_at(&image.location, user, memory, 8)?;
        let described = Texture::from_words(words[..8].try_into().unwrap_or_default());
        let number = texel_number(described.number_format);
        if number != TexelNumber::Float {
            numbers.push((image.binding, number));
        }
    }
    let mut samplers = Vec::new();
    for sampler in &module.resources.samplers {
        let words = words_at(&sampler.location, user, memory, 4)?;
        samplers.push((sampler.binding, words.first().copied().unwrap_or_default()));
    }
    if bindings(samplers.iter().copied(), std::iter::empty()).is_empty() {
        return Ok((numbers, Vec::new()));
    }
    let mut images = Vec::new();
    for image in &module.resources.images {
        let words = words_at(&image.location, user, memory, 8)?;
        images.push((image.binding, words[..8].try_into().unwrap_or_default()));
    }
    Ok((numbers, bindings(samplers.into_iter(), images.into_iter())))
}

fn module(image: WordPath, sampler: WordPath, short_descriptor: bool) -> Module {
    let mut plan = ResourcePlan::default();
    plan.images.push(ImageResource {
        value: ValueId(0),
        location: image,
        short_descriptor,
        shape: ImageShape::Plane,
        stored: false,
        descriptor: None,
        descriptor_set: 0,
        binding: 2,
    });
    plan.samplers.push(SamplerResource {
        value: ValueId(1),
        location: sampler,
        descriptor: None,
        descriptor_set: 0,
        binding: 7,
    });
    Module::binding(plan)
}

#[derive(Default)]
struct Guest {
    calls: Mutex<Vec<(u64, usize)>>,
    fail_from: Option<usize>,
    force: bool,
}

impl GuestAccess for Guest {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let mut calls = self.calls.lock().expect("trace");
        calls.push((address, bytes.len()));
        let n = calls.len();
        if self.fail_from.is_some_and(|first| n >= first) {
            return Err(RegistryError::new("stage", "read", format!("fault {n}")));
        }
        bytes.fill(0);
        match address {
            0x100 => bytes[..4].copy_from_slice(&(0x200u32 + n as u32 * 64).to_le_bytes()),
            0x800 if self.force => bytes[..4].copy_from_slice(&FORCE.to_le_bytes()),
            0x800 => (),
            _ => {
                let number = if n == 1 { 4u32 } else { 9 };
                bytes[4..8].copy_from_slice(&(number << 26).to_le_bytes());
                bytes[12..16].copy_from_slice(&((8 + n as u32) << 28).to_le_bytes());
            }
        }
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!()
    }
}

type Trace = (Result<Second, String>, Vec<(u64, usize)>);

fn compare(module: &Module, user: &[u32], force: bool, fail_from: Option<usize>) -> Trace {
    let run = |old| {
        let guest = Guest {
            force,
            fail_from,
            ..Guest::default()
        };
        let numbers = if old { original } else { numbered };
        let result = numbers(module, user, &guest).and_then(|numbers| {
            let tables = image_tables(module, &mut Modules::new(true), user, &guest)?;
            Ok((tables, Vec::new(), numbers))
        });
        let trace = guest.calls.into_inner().expect("trace");
        (result.map_err(|error| error.to_string()), trace)
    };
    let expected = run(true);
    let actual = run(false);
    assert_eq!(actual, expected);
    actual
}

#[test]
fn separate_number_sampler_forced_image_and_shape_observations() {
    let path = WordPath::user_data(0).behind(0);
    for short in [true, false] {
        let module = module(path.clone(), WordPath::user_data(2).behind(0), short);
        for force in [false, true] {
            let user = [0x400, 0, 0x800, 0];
            let (answer, trace) = compare(&module, &user, force, None);
            let mut reads = vec![(0x400, 32), (0x800, 16)];
            if force {
                reads.push((0x400, 32));
            }
            let width = if short { 4 } else { 8 };
            reads.push((0x400, width * 4));
            assert_eq!(trace, reads);
            let (tables, _, (numbers, decoded)) = answer.expect("specialization");
            assert_eq!(numbers, [(2, TexelNumber::Unsigned)]);
            assert_eq!(decoded, if force { vec![2, 7] } else { vec![] });
            assert_eq!(tables[0].1.len(), width);
            assert_eq!(tables[0].1[3], (8 + reads.len() as u32) << 28);
            for fault in 1..=reads.len() {
                let (answer, trace) = compare(&module, &user, force, Some(fault));
                // The existing shape plan retries a failed union with exact reads.
                let last = fault + usize::from(fault == reads.len());
                assert_eq!(trace.len(), last);
                assert!(
                    answer
                        .expect_err("fault")
                        .contains(&format!("fault {last}"))
                );
            }
        }
    }
}

#[test]
fn direct_words_change_each_draw_and_missing_words_stop_before_later_reads() {
    let direct = module(WordPath::user_data(0), WordPath::user_data(8), false);
    let mut user = [0; 12];
    for (format, expected) in [(5, TexelNumber::Signed), (4, TexelNumber::Unsigned)] {
        user[1] = format << 26;
        let (answer, trace) = compare(&direct, &user, false, None);
        assert!(trace.is_empty());
        assert_eq!(answer.expect("direct").2.0, [(2, expected)]);
    }
    user[1] = 9 << 26;
    user[8] = FORCE;
    assert_eq!(
        compare(&direct, &user, false, None).0.expect("sRGB").2.1,
        [2, 7]
    );
    for size in [7, 11] {
        assert!(compare(&direct, &user[..size], false, None).0.is_err());
    }
    let missing = module(
        WordPath::user_data(4),
        WordPath::user_data(0).behind(0),
        true,
    );
    let (error, trace) = compare(&missing, &[0x800, 0, 0, 0, 0, 0, 0, 0], true, None);
    assert!(error.is_err() && trace.is_empty());
}

#[test]
fn nested_path_follows_a_new_parent_for_each_use() {
    let image = WordPath::user_data(0).behind(0).behind(0);
    let module = module(image, WordPath::user_data(2), false);
    let (answer, trace) = compare(&module, &[0x100, 0, FORCE, 0, 0, 0], false, None);
    assert!(answer.is_ok());
    assert_eq!(
        trace,
        [
            (256, 8),
            (576, 32),
            (256, 8),
            (704, 32),
            (256, 8),
            (832, 32)
        ]
    );
}
