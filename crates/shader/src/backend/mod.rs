mod spirv;

use spirv::{Half, emit, emit_form};

use crate::model::{CompiledShader, CutForms, Error, Program, ShaderBinary};
use crate::passes::{Analysis, cut};

/// The module, and for a dispatch (`dispatch`) its two halves where it can be cut
/// (`passes/cut.rs`).
pub(crate) fn compiled(
    binary: &ShaderBinary,
    ir: Program,
    analysis: Analysis,
    dispatch: bool,
) -> Result<CompiledShader, Error> {
    let spirv = emit(binary, &ir, &analysis)?;
    let cut = match dispatch {
        true => emit_cut(binary, &ir, &analysis),
        false => Err("not a dispatch".into()),
    };
    let (constants, resources) = (analysis.discovery.constants, analysis.discovery.resources);
    Ok(CompiledShader {
        ir,
        constants,
        resources,
        spirv,
        cut,
    })
}

/// A compute program's two halves, or why it stays one dispatch.
fn emit_cut(
    binary: &ShaderBinary,
    program: &Program,
    analysis: &Analysis,
) -> Result<CutForms, String> {
    let resources = &analysis.discovery.resources;
    let limits = resources.thread_limits.is_some();
    let halves = cut::halves(program, &binary.registers, limits)?;
    // One binding past every other, the GDS's included (a cut program has none).
    let binding = resources.gds_binding(true).ok_or("no binding is left")?;
    let carried = halves.carried.as_slice();
    let form = |(program, live): &(Program, Vec<bool>), half| {
        let form = (live.as_slice(), Some((half, binding, carried)));
        emit_form(binary, (program, analysis), form).map_err(|error| error.to_string())
    };
    let [x, y, z] = binary.registers.workgroup_size;
    let threads = x.max(1) * y.max(1) * z.max(1);
    Ok(CutForms {
        first: form(&halves.first, Half::First)?,
        second: form(&halves.second, Half::Second)?,
        binding,
        dwords: halves.dwords,
        carried: carried.len() as u32,
        group_dwords: halves.dwords + carried.len() as u32 * threads,
    })
}
