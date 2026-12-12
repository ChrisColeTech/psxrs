//! On the device (opt-in, `PSXRS_VULKAN=1`): a range over two grid cells, inside a run
//! imported before (`guest_prefetch.rs`), binds that import at its offset with no import of
//! its own, and the device reads the guest's bytes either side of the cell boundary there.
use std::sync::Arc;

use ash::vk;

use super::{GuestImports, shared};
use crate::services::host_imports::take_host_imports;
use crate::services::platform::context::Context;
use crate::services::platform::host_spans::IMPORT_CHUNK;
use crate::services::platform::resources::{Commands, HostBuffer};
use crate::services::renderer::request::GuestRange;

const RUN: usize = 4 << 20;
const ALIGN: usize = 64 << 10;

#[test]
fn a_range_over_two_cells_inside_an_imported_run_binds_it_with_no_new_import() {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        eprintln!("covering import fixture compiled; device check skipped (PSXRS_VULKAN unset)");
        return;
    }
    let context = Arc::new(Context::create_selected().expect("device"));
    let mut words = vec![0u32; (RUN + ALIGN) / 4];
    let skip = (words.as_ptr() as usize).next_multiple_of(ALIGN) - words.as_ptr() as usize;
    let memory = &mut words[skip / 4..(skip + RUN) / 4];
    (0..memory.len()).for_each(|index| memory[index] = index as u32 ^ 0x5a5a_0000);
    let run = memory.as_ptr() as usize;
    let host = ash::ext::external_memory_host::Device::new(&context.instance, &context.device);
    // The run is imported already, as the worker importing ahead does; its guest start is
    // 1 MiB before a cell boundary.
    let (whole, at) = shared(&context, &host, run, RUN as u64).expect("run import");
    assert_eq!(at, 0);
    let before = take_host_imports().live;
    let base = run + (256 << 10);
    let range = GuestRange {
        base,
        offset: 0x100,
        bytes: (2 << 20) - 0x200,
        import: 2 << 20,
        removals: 0,
        stored: None,
        address: IMPORT_CHUNK - (768 << 10) + 0x100,
    };
    let mut imports = GuestImports::create(&context).expect("imports");
    let (chunk, at) = imports.chunk(&range).expect("bound");
    assert_eq!(take_host_imports().live, before, "no new import");
    assert!(Arc::ptr_eq(&chunk, &whole), "the run's import");
    assert_eq!(at, 256 << 10, "at the range's base in the run");
    // The device reads 64 bytes across the cell boundary there.
    let boundary = (at + (768 << 10)) as usize;
    let mut read = HostBuffer::read_back(&context, 64).expect("read-back buffer");
    let mut commands = Commands::create(&context).expect("commands");
    let region = [vk::BufferCopy::default()
        .src_offset(boundary as u64 - 32)
        .size(64)];
    commands
        .run(None, None, |command| {
            // SAFETY: both buffers are live, the region is inside both.
            let device = &context.device;
            unsafe { device.cmd_copy_buffer(command, chunk.buffer, read.buffer, &region) };
            Ok(())
        })
        .expect("copy");
    let found = read.bytes_mut().to_vec();
    let want: Vec<u8> = (memory[(boundary - 32) / 4..(boundary + 32) / 4].iter())
        .flat_map(|it| it.to_le_bytes())
        .collect();
    assert_eq!(found, want, "the guest's bytes either side of the boundary");
    drop((imports, chunk, whole));
    drop(words);
}
