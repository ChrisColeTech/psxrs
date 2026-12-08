//! libSceGnmDriver's VGT-control packets and workload-stream handles: `sceGnmResetVgtControl`
//! and `sceGnmSetVgtControl` write `IA_MULTI_VGT_PARAM`; the workload calls create, begin, end
//! and destroy a stream handle. Each validates its arguments and writes its output.
//! reference-matched: shadPS4Plus `gnmdriver/gnmdriver.cpp:1501-1519` (reset vgt), `:2008-2048`
//! (set vgt, base branch), `:228-236` (create), `:309-312` (destroy), `:181-190` (begin),
//! `:931-936` (end); the exports `MYRtYhojKdA`, `cFCp0NX8wf0`, `5udAm+6boVg`, `UtObDRQiGbs`,
//! `ihxrbsoSKWc`, `Fa3x75OOLRA`.

use std::sync::Arc;

use crate::gnm_packets::{REFUSED, SET_CONTEXT_REGISTER, set, write};
use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceGnmDriver";

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    type Writer = fn(&dyn Args) -> Result<Value, RegistryError>;
    let calls: [(&str, &str, usize, Writer); 6] = [
        ("MYRtYhojKdA", "sceGnmResetVgtControl", 2, reset_vgt),
        ("cFCp0NX8wf0", "sceGnmSetVgtControl", 5, set_vgt),
        (
            "5udAm+6boVg",
            "sceGnmCreateWorkloadStream",
            2,
            create_workload,
        ),
        ("UtObDRQiGbs", "sceGnmDestroyWorkloadStream", 0, zero),
        ("ihxrbsoSKWc", "sceGnmBeginWorkload", 2, begin_workload),
        ("Fa3x75OOLRA", "sceGnmEndWorkload", 1, end_workload),
    ];
    for (nid, name, arity, writer) in calls {
        registry.register_with_arity(LIBRARY, nid, name, arity, Arc::new(writer))?;
    }
    Ok(())
}

fn zero(_: &dyn Args) -> Result<Value, RegistryError> {
    Ok(Value::Integer(0))
}

fn reset_vgt(args: &dyn Args) -> Result<Value, RegistryError> {
    let (buffer, size) = (
        args.integer(0).unwrap_or(0),
        args.integer(1).unwrap_or(0) as u32,
    );
    if buffer == 0 || size != 3 {
        return Ok(Value::Integer(REFUSED));
    }
    write(args, buffer, &set(SET_CONTEXT_REGISTER, 0x2aa, &[0xff]))?;
    Ok(Value::Integer(0))
}

fn set_vgt(args: &dyn Args) -> Result<Value, RegistryError> {
    let integer = |index| args.integer(index).unwrap_or(0);
    let (buffer, size) = (integer(0), integer(1) as u32);
    let prim = integer(2) as u32;
    let (partial, switch) = (integer(3) as u32, integer(4) as u32);
    if buffer == 0 || size != 3 || prim >= 0x100 || (partial | switch) >= 2 {
        return Ok(Value::Integer(REFUSED));
    }
    let value = (partial & 1) << 0x10 | (prim & 0xffff);
    write(args, buffer, &set(SET_CONTEXT_REGISTER, 0x2aa, &[value]))?;
    Ok(Value::Integer(0))
}

fn create_workload(args: &dyn Args) -> Result<Value, RegistryError> {
    let param = args.integer(0).unwrap_or(0);
    let output = args.integer(1).unwrap_or(0);
    if param == 0 || output == 0 {
        return Ok(Value::Integer(3));
    }
    args.write_memory(output, &1u32.to_le_bytes())?;
    Ok(Value::Integer(0))
}

fn begin_workload(args: &dyn Args) -> Result<Value, RegistryError> {
    let stream = args.integer(0).unwrap_or(0) as u32;
    let output = args.integer(1).unwrap_or(0);
    if output == 0 {
        return Ok(Value::Integer(3));
    }
    let handle: u32 = u32::from(stream < 0x10);
    args.write_memory(output, &handle.to_le_bytes())?;
    Ok(Value::Integer(u64::from(0xf < stream)))
}

fn end_workload(args: &dyn Args) -> Result<Value, RegistryError> {
    let workload = args.integer(0).unwrap_or(0);
    if workload == 0 {
        return Ok(Value::Integer(2));
    }
    Ok(Value::Integer(
        u64::from(0xf < (workload >> 0x38) & 0xff) * 2,
    ))
}
