//! Warm complete stage calls, including source check and both module lookups.
use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

use shader::ShaderStage;

use super::{Error, FORCE, GuestAccess, Module, Modules, RegistryError, numbered, original};
use crate::constants::registers::{PIXEL_INPUT_ENABLE, PIXEL_PROGRAM, VERTEX_PROGRAM};
use crate::model::Registers;
use crate::services::renderer::stages::{Stage, stage};

struct Memory(Vec<u8>);

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let start = address as usize;
        bytes.copy_from_slice(&self.0[start..start + bytes.len()]);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!()
    }
}

// Synthetic binary-info record as in tests/stages.rs.
fn install(memory: &mut Memory, address: usize, code: &[u32]) {
    let literal = code.len() as u32 / 2 + 2;
    let mut words = vec![0xbeeb_03ff, literal];
    words.extend(code);
    words.resize((literal as usize + 1) * 2, 0);
    words.extend([*b"OrbS", [b'h', b'd', b'r', 7]].map(u32::from_le_bytes));
    words.extend([((code.len() as u32 + 2) * 4) << 8 | 4, 0, 9, 0, 0]);
    let slots = memory.0[address..].as_chunks_mut::<4>().0;
    for (slot, word) in slots.iter_mut().zip(words) {
        slot.copy_from_slice(&word.to_le_bytes());
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Case {
    Vertex,
    Direct,
    Table,
    Four,
    Short,
    Forced,
}

struct Draw {
    registers: Registers,
    place: (u32, ShaderStage),
    memory: Memory,
    modules: Modules,
}

impl Draw {
    fn new(case: Case, shape: u32) -> Self {
        let mut memory = Memory(vec![0; 0x3000]);
        let mut registers = Registers::new().expect("registers");
        let mut user = [0; 16];
        user[0] = 0x10;
        let place = if case == Case::Vertex {
            install(
                &mut memory,
                0x1000,
                &[0x7e00_0280, 0xf800_08cf, 0, 0xbf81_0000],
            );
            (VERTEX_PROGRAM, ShaderStage::Vertex)
        } else {
            let table = case != Case::Direct;
            registers.write(PIXEL_INPUT_ENABLE, &[2]).expect("weights");
            let count = if case == Case::Four { 4 } else { 1 };
            // Interpolate uv; sample into v[8:11] and up, export one channel per T#.
            let mut code = vec![
                if table { 0xbefc_0308 } else { 0xbefc_030c },
                0xc808_0000,
                0xc809_0001,
                0xc80c_0100,
                0xc80d_0101,
                0x7e08_0280,
                0x7e0a_0280,
            ];
            for i in 0..count {
                if table {
                    code.push(0xc0c6_0100 | (i * 8));
                }
                let short = u32::from(case == Case::Short) << 15;
                code.push(0xf090_0f00 | short);
                let operands = if table { 0x0023_0002 } else { 0x0040_0002 };
                code.push(operands | ((8 + i * 4) << 8));
            }
            let export = if count == 4 { 0x1410_0c08 } else { 0x0b0a_0908 };
            code.extend([0xf800_180f, export, 0xbf81_0000]);
            install(&mut memory, 0x1000, &code);
            user[3] = if table { 8 } else { 12 } << 1;
            if table {
                user[4] = 0x2000;
                for i in 0..count as usize {
                    let start = 0x2000 + i * 32;
                    memory.0[start + 15] = (shape << 4) as u8;
                    if case == Case::Forced {
                        user[8] = FORCE;
                        memory.0[start + 7] = 9 << 2;
                    }
                }
            } else {
                user[7] = shape << 28;
            }
            (PIXEL_PROGRAM, ShaderStage::Pixel)
        };
        registers.write(place.0, &user).expect("program");
        Self {
            registers,
            place,
            memory,
            modules: Modules::new(true),
        }
    }

    fn evaluate<const OLD: bool>(&mut self) -> Result<Stage, Error> {
        let args = (&self.registers, self.place, &mut self.modules, &self.memory);
        if OLD {
            stage(args.0, args.1, args.2, args.3, original)
        } else {
            stage(args.0, args.1, args.2, args.3, numbered)
        }
    }
}

fn verify(case: Case, draw: &mut Draw) -> Arc<Module> {
    let first = draw.evaluate::<true>().expect("original");
    let new = draw.evaluate::<false>().expect("candidate");
    assert!(Arc::ptr_eq(&first.module, &new.module));
    let images = &new.module.resources.images;
    match case {
        Case::Vertex => assert!(images.is_empty()),
        Case::Four => assert_eq!(images.len(), 4),
        Case::Direct => assert!(images[0].location.hops.is_empty()),
        _ => assert_eq!(images[0].location.hops.len(), 1),
    }
    if case != Case::Vertex {
        let (_, (tables, _, (_, decoded)), _) = draw.modules.seconds.values().next().expect("key");
        assert_eq!(!decoded.is_empty(), case == Case::Forced);
        if case != Case::Direct {
            assert_eq!(tables[0].1.len(), if case == Case::Short { 4 } else { 8 });
        }
    }
    first.module
}

#[test]
fn complete_stage_tracks_shape_changes_in_a_warm_cache() {
    use Case::*;
    for case in [Direct, Table, Four, Short, Forced] {
        let mut draw = Draw::new(case, 9);
        let first = verify(case, &mut draw);
        let mut changed = Draw::new(case, 10);
        changed.modules = draw.modules;
        let second = verify(case, &mut changed);
        assert_ne!(
            first.resources.images[0].shape,
            second.resources.images[0].shape
        );
        draw.modules = changed.modules;
        assert!(Arc::ptr_eq(&first, &verify(case, &mut draw)));
    }
}

fn time<const OLD: bool>(draws: &mut [Draw], order: &[usize], rounds: usize) -> f64 {
    let start = Instant::now();
    for _ in 0..rounds {
        for &index in order {
            black_box(
                black_box(&mut draws[index])
                    .evaluate::<OLD>()
                    .expect("stage"),
            );
        }
    }
    start.elapsed().as_secs_f64() * 1e9 / (rounds * order.len()) as f64
}

#[test]
fn warm_stage_pairs() {
    if cfg!(debug_assertions) {
        return;
    }
    use Case::*;
    let cases = [Vertex, Direct, Table, Four, Short, Forced];
    let mut draws = cases.map(|case| {
        let mut draw = Draw::new(case, 9);
        verify(case, &mut draw);
        draw
    });
    let mixed = [0, 2, 0, 3, 0, 1, 0, 3, 0, 4, 0, 2, 0, 3, 0, 1, 0, 5, 0, 3];
    for i in 0..=cases.len() {
        let one = [i];
        let order = if i == cases.len() {
            &mixed[..]
        } else {
            &one[..]
        };
        let rounds = 20000 / order.len();
        time::<true>(&mut draws, order, rounds / 10);
        time::<false>(&mut draws, order, rounds / 10);
        let mut samples = [Vec::new(), Vec::new(), Vec::new()];
        for pair in 0..12 {
            let mut run = |old| {
                if old {
                    time::<true>(&mut draws, order, rounds)
                } else {
                    time::<false>(&mut draws, order, rounds)
                }
            };
            let old_first = pair % 2 == 0;
            let (a, b) = (run(old_first), run(!old_first));
            let (old, new) = if old_first { (a, b) } else { (b, a) };
            samples[0].push(old);
            samples[1].push(new);
            samples[2].push(old - new);
        }
        let summary = samples.map(|mut v| {
            v.sort_by(f64::total_cmp);
            [v[0], (v[5] + v[6]) / 2., v[11]]
        });
        eprintln!(
            "{:?} ns/stage old,new,saved min/median/max {summary:.2?}",
            cases.get(i)
        );
    }
}
