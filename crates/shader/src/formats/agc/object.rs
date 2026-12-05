use super::view::View;
use crate::constants::agc::{
    DISPATCH_WAVE32, OBJECT_BYTES, OBJECT_CONTEXT, OBJECT_CONTEXT_COUNT, OBJECT_HEADER_SIZE,
    OBJECT_INPUT_COUNT, OBJECT_INPUTS, OBJECT_OUTPUT_COUNT, OBJECT_OUTPUTS, OBJECT_SHADER,
    OBJECT_SHADER_COUNT, OBJECT_SHADER_SIZE, OBJECT_SIGNATURE, OBJECT_SPECIALS,
    OBJECT_SPECIALS_SIZE, OBJECT_STAGE, PIXEL_INPUT_CONTROL, PIXEL_WAVE32, REGISTER_BYTES,
    SEMANTIC_BYTES, SEMANTIC_LIMIT, SPECIALS_BYTES, SPECIALS_DISPATCH, SPECIALS_DRAW,
    SPECIALS_PRIMITIVE, SPECIALS_STAGES, SPECIALS_USER_DATA, SPECIALS_USER_VGPRS, STAGE_LAST_READ,
    STAGES_ENABLE, STAGES_GEOMETRY_WAVE32,
};
use crate::model::gfx10::WaveSize;
use crate::model::{AgcRegister, AgcSemantic, AgcShader, AgcSpecials, AgcStage, Error};

fn register(view: &View<'_>, offset: usize, field: &'static str) -> Result<AgcRegister, Error> {
    Ok(AgcRegister {
        index: view.word(offset, field)?,
        value: view.word(offset + 4, field)?,
    })
}

/// The table a pointer field names: `count` records of `size` bytes. The pointer is stored
/// relative to its own field, and the table lies inside the object.
fn table<'a>(
    object: &View<'a>,
    pointer: usize,
    count: usize,
    size: usize,
    field: &'static str,
) -> Result<View<'a>, Error> {
    if count == 0 {
        return object.part(pointer, 0, field);
    }
    let relative = object.wide_size(pointer, field)?;
    let start = pointer
        .checked_add(relative)
        .filter(|start| relative != 0 && *start >= OBJECT_BYTES)
        .ok_or_else(|| object.error(pointer, field, format!("bad pointer 0x{relative:x}")))?;
    object.part(start, count * size, field)
}

fn registers(
    object: &View<'_>,
    pointer: usize,
    count: usize,
    field: &'static str,
) -> Result<Vec<AgcRegister>, Error> {
    let table = table(object, pointer, count, REGISTER_BYTES, field)?;
    (0..count)
        .map(|index| register(&table, index * REGISTER_BYTES, field))
        .collect()
}

fn semantics(
    object: &View<'_>,
    pointer: usize,
    count: usize,
    field: &'static str,
) -> Result<Vec<AgcSemantic>, Error> {
    if count > SEMANTIC_LIMIT {
        return Err(object.error(pointer, field, format!("{count} semantics")));
    }
    let table = table(object, pointer, count, SEMANTIC_BYTES, field)?;
    (0..count)
        .map(|index| table.word(index * SEMANTIC_BYTES, field).map(AgcSemantic))
        .collect()
}

fn specials(object: &View<'_>) -> Result<AgcSpecials, Error> {
    let field = "special registers";
    let size = usize::from(object.half(OBJECT_SPECIALS_SIZE, "special registers size")?);
    if size != SPECIALS_BYTES {
        let text = format!("expected {SPECIALS_BYTES} bytes, found {size}");
        return Err(object.error(OBJECT_SPECIALS_SIZE, "special registers size", text));
    }
    let view = table(object, OBJECT_SPECIALS, 1, size, field)?;
    Ok(AgcSpecials {
        geometry_control: register(&view, 0, field)?,
        stages_enable: register(&view, SPECIALS_STAGES, field)?,
        dispatch_modifier: view.word(SPECIALS_DISPATCH, field)?,
        user_data_range: [
            view.half(SPECIALS_USER_DATA, field)?,
            view.half(SPECIALS_USER_DATA + 2, field)?,
        ],
        draw_modifier: view.long(SPECIALS_DRAW, field)?,
        output_primitive: register(&view, SPECIALS_PRIMITIVE, field)?,
        user_vgprs: register(&view, SPECIALS_USER_VGPRS, field)?,
    })
}

/// The wave size, from the register or modifier each stage keeps it in.
fn wave(
    object: &View<'_>,
    stage: AgcStage,
    context: &[AgcRegister],
    specials: &AgcSpecials,
) -> Result<WaveSize, Error> {
    let narrow = match stage {
        AgcStage::Compute => specials.dispatch_modifier & DISPATCH_WAVE32,
        AgcStage::Pixel => {
            let control = context
                .iter()
                .find(|register| register.index == PIXEL_INPUT_CONTROL)
                .ok_or_else(|| {
                    let text = format!("no register 0x{PIXEL_INPUT_CONTROL:x}");
                    object.error(OBJECT_CONTEXT, "pixel wave size", text)
                })?;
            control.value & PIXEL_WAVE32
        }
        AgcStage::Geometry => {
            let stages = specials.stages_enable;
            if stages.index != STAGES_ENABLE {
                let text = format!("register 0x{:x}, not 0x{STAGES_ENABLE:x}", stages.index);
                return Err(object.error(OBJECT_SPECIALS, "geometry wave size", text));
            }
            stages.value & STAGES_GEOMETRY_WAVE32
        }
    };
    Ok(if narrow == 0 {
        WaveSize::Wave64
    } else {
        WaveSize::Wave32
    })
}

/// The stage number of the object at the start of `view` when `read` doesn't read it: hull
/// and the halves of fused shaders (rps5e `agc/shader.rs:56-63` names 3 to 7; GTA VI also
/// has 8).
pub(super) fn unread_stage(view: &View<'_>) -> Result<Option<u8>, Error> {
    view.expect(0, OBJECT_SIGNATURE, "shader object signature")?;
    let stage = view.byte(OBJECT_STAGE, "stage")?;
    Ok((stage > STAGE_LAST_READ).then_some(stage))
}

/// Reads the shader object at the start of `view`, which may run past its end.
pub(super) fn read(view: &View<'_>) -> Result<AgcShader, Error> {
    view.expect(0, OBJECT_SIGNATURE, "shader object signature")?;
    let size = view.size(OBJECT_HEADER_SIZE, "shader object size")?;
    let object = view.part(0, size, "shader object")?;
    object.part(0, OBJECT_BYTES, "shader object")?;
    let stage = match object.byte(OBJECT_STAGE, "stage")? {
        0 => AgcStage::Compute,
        1 => AgcStage::Pixel,
        2 => AgcStage::Geometry,
        other => {
            let text = format!("stage {other} is not read");
            return Err(object.error(OBJECT_STAGE, "stage", text));
        }
    };
    let count = |offset, field| object.byte(offset, field).map(usize::from);
    let contexts = count(OBJECT_CONTEXT_COUNT, "context register count")?;
    let shaders = count(OBJECT_SHADER_COUNT, "shader register count")?;
    let inputs = object.size(OBJECT_INPUT_COUNT, "input semantic count")?;
    let outputs = usize::from(object.half(OBJECT_OUTPUT_COUNT, "output semantic count")?);
    let context = registers(&object, OBJECT_CONTEXT, contexts, "context registers")?;
    let specials = specials(&object)?;
    Ok(AgcShader {
        stage,
        wave: wave(&object, stage, &context, &specials)?,
        shader_bytes: object.size(OBJECT_SHADER_SIZE, "shader size")?,
        shader: registers(&object, OBJECT_SHADER, shaders, "shader registers")?,
        context,
        specials,
        inputs: semantics(&object, OBJECT_INPUTS, inputs, "input semantics")?,
        outputs: semantics(&object, OBJECT_OUTPUTS, outputs, "output semantics")?,
    })
}
