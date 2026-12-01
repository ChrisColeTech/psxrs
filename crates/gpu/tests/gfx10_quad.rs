//! `sprite`, a PS5 title's own vertex and pixel program, draws a textured quad on physical
//! device 1. Opt-in: `PSXRS_VULKAN=1` and `PSXRS_GFX10_TITLE=<extracted title folder>`. The
//! programs are read when the test runs. All the data is made up.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "support/gfx10_bindings.rs"]
mod gfx10_bindings;
#[path = "support/gfx10_device.rs"]
mod gfx10_device;
#[path = "support/gfx10_quad_data.rs"]
mod gfx10_quad_data;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
mod services;

use ash::vk::{Format, PrimitiveTopology};
use gfx10_bindings::{Memory, Vertices, bindings};
use gfx10_device::{Device, Draw, enabled};
use gfx10_quad_data::{
    BASE, COLOR_RECORD, CONSTANTS, HEIGHT, QUAD, WIDTH, expected, memory, pixel_bindings, user_data,
};
use gfx10_support::title;
use gpu::model;
use services::renderer::request::Bound;
use shader::{AgcProgram, CompiledShader, fetch_plan};

struct Scene {
    device: Device,
    memory: Memory,
    vertex: Vertices,
    pixel: CompiledShader,
}

impl Scene {
    /// The pixels that differ from the quad. `first` is Vulkan's first vertex (or vertex
    /// offset), and `bases` are the program's own first vertex and instance.
    fn differing(&mut self, first: u32, bases: [u32; 2], indices: &[u16]) -> usize {
        let user_data = user_data(bases);
        let (buffers, program) = self.vertex.compile(&self.memory, &user_data);
        let vertices = first..=first + 3;
        let data = (&self.memory, &user_data[..]);
        let mut vertex_bindings = bindings(&program, &buffers, data, &vertices, &(0..=0));
        let [matrix] = program.resources.buffers.as_slice() else {
            panic!("{:?}", program.resources.buffers);
        };
        let bytes = self.memory.bytes(CONSTANTS, 64);
        vertex_bindings.push((matrix.binding, Bound::Storage(bytes)));
        let (topology, count) = match indices.len() {
            0 => (PrimitiveTopology::TRIANGLE_STRIP, 4),
            count => (PrimitiveTopology::TRIANGLE_LIST, count as u32),
        };
        let texels = self.device.draw(Draw {
            vertex: &program,
            vertex_bindings,
            pixel: &self.pixel,
            pixel_bindings: pixel_bindings(&self.pixel),
            format: Format::R8G8B8A8_UNORM,
            size: (WIDTH, HEIGHT),
            topology,
            vertices: (first as i32, count),
            indices,
        });
        let wanted = (0..WIDTH * HEIGHT).map(|index| expected(index % WIDTH, index / WIDTH));
        let pairs = texels.iter().zip(wanted);
        pairs
            .filter(|(texel, wanted)| texel.to_le_bytes() != *wanted)
            .count()
    }
}

fn scene() -> Option<Scene> {
    let (Some(folder), true) = (title::folder(), enabled()) else {
        println!("skipped: set PSXRS_VULKAN=1 and PSXRS_GFX10_TITLE");
        return None;
    };
    let programs = title::programs(&folder);
    let program = |name: &str| -> &AgcProgram {
        let found = programs.iter().find(|named| named.name == name);
        &found.unwrap_or_else(|| panic!("no {name}")).program
    };
    let vertex = program("sprite.shader:vertex");
    let binary = vertex.binary(vec![0; 10]).expect("a binary");
    // A gfx10 T# for a 2D image is type 9 in word 3, as on the PS4.
    let mut user_data = vec![0; 12];
    user_data[3] = 9 << 28;
    let pixel = program("sprite.shader:pixel");
    let pixel = pixel.binary(user_data).expect("a binary");
    let device = Device::create();
    println!("{}", device.name);
    Some(Scene {
        device,
        memory: memory(),
        vertex: Vertices {
            plan: fetch_plan(&binary).expect("a plan"),
            binary,
        },
        pixel: shader::compile(&pixel).expect("the pixel program"),
    })
}

/// The first vertex comes from Vulkan, from the program's own word, or partly from each.
#[test]
fn sprite_draws_a_textured_quad() {
    let Some(mut scene) = scene() else { return };
    for indices in [&[][..], &QUAD] {
        for first in [BASE, 0, 2] {
            let bases = [BASE - first, COLOR_RECORD];
            let differing = scene.differing(first, bases, indices);
            let count = indices.len();
            println!("{count} indices, first vertex {first} and {bases:?}: {differing} differ");
            assert_eq!(differing, 0);
        }
        // Added twice, every vertex is past the last record, so nothing is drawn.
        let twice = scene.differing(BASE, [BASE, COLOR_RECORD], indices);
        // Another colour record, and no base at all.
        let color = scene.differing(BASE, [0, COLOR_RECORD + 1], indices);
        let none = scene.differing(0, [0, COLOR_RECORD], indices);
        println!("wrong on purpose: {twice}, {color} and {none} of 160 differ");
        assert_eq!((twice, color), (48, 48));
        assert!(none > 48);
    }
}
