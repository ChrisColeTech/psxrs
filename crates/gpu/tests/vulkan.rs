use std::time::Instant;

use gpu::execute_compute;
use shader::{
    DispatchSize, Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile_dispatch,
};

#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;

const SLICE: [u8; 16] = [
    0x82, 0x00, 0x02, 0x34, 0x00, 0x10, 0x70, 0xe0, 0x01, 0x00, 0x00, 0x80, 0x00, 0x00, 0x81, 0xbf,
];

#[test]
fn dispatches_wave64_slice_on_physical_device_one_when_enabled()
-> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        return Ok(());
    }
    let user_data = vec![0, 0, 256, 0];
    let module = compile_dispatch(&ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: SLICE.to_vec(),
        registers: ShaderRegisters::compute(user_data.clone()),
    })?;
    let started = Instant::now();
    // `execute_compute` runs one group, with 256 bytes of its own and nothing else.
    let one = DispatchSize::Groups([1; 3]);
    let report = dispatch::run(&module, one, &user_data, |inputs| {
        execute_compute(inputs.spirv)
    })??;
    let expected: Vec<u32> = (0..64).collect();
    // The index is the PSXRS_GPU_BUS card's, whichever that is (device_selection.rs).
    assert_eq!(report.values, expected);
    println!(
        "device={} driver={} dispatch_ms={:.3} total_ms={:.3}",
        report.device_name,
        report.driver_version,
        report.dispatch_time.as_secs_f64() * 1000.0,
        started.elapsed().as_secs_f64() * 1000.0
    );
    Ok(())
}
