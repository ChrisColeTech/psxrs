use super::view::View;
use crate::constants::DWORD_BYTES;
use crate::constants::agc::{
    CHECKSUM_COMPUTE, CHECKSUM_GEOMETRY, CHECKSUM_OFFSET_MASK, CHECKSUM_PIXEL, DEBUG_ALIGNMENT,
    DEBUG_MAGIC, FOOTER_BYTES, FOOTER_CODE_BYTES, FOOTER_DATA_BYTES, FOOTER_HASH, FOOTER_MAGIC,
    OBJECT_SHADER,
};
use crate::model::{AgcProgram, AgcShader, AgcStage, Error};

/// What a shader object says about its footer.
#[derive(Clone, Copy)]
pub(super) struct Checksum {
    /// The footer's offset from the first instruction.
    pub offset: usize,
    pub hash: u32,
}

/// Reads the checksum pair of `shader`, whose object is at `object`, and checks the offset
/// against the shader's size.
pub(super) fn checksum(object: &View<'_>, shader: &AgcShader) -> Result<Checksum, Error> {
    let index = match shader.stage {
        AgcStage::Compute => CHECKSUM_COMPUTE,
        AgcStage::Pixel => CHECKSUM_PIXEL,
        AgcStage::Geometry => CHECKSUM_GEOMETRY,
    };
    let field = "program checksum";
    let values: Vec<u32> = shader
        .shader
        .iter()
        .filter(|register| register.index == index)
        .map(|register| register.value)
        .collect();
    let [place, hash] = values.as_slice() else {
        let text = format!(
            "register 0x{index:x} occurs {} times, not twice",
            values.len()
        );
        return Err(object.error(OBJECT_SHADER, field, text));
    };
    let offset = (place & CHECKSUM_OFFSET_MASK) as usize;
    if offset + FOOTER_BYTES != shader.shader_bytes {
        let size = shader.shader_bytes;
        let text = format!("footer at 0x{offset:x} of a shader of 0x{size:x} bytes");
        return Err(object.error(OBJECT_SHADER, field, text));
    }
    Ok(Checksum {
        offset,
        hash: *hash,
    })
}

/// The code in a shader's bytes (first instruction to footer), as long as the footer says. The
/// debug block must follow it.
pub(super) fn code<'a>(text: &View<'a>, checksum: Checksum) -> Result<View<'a>, Error> {
    let footer = text.part(checksum.offset, FOOTER_BYTES, "footer")?;
    footer.expect(0, FOOTER_MAGIC, "footer signature")?;
    let hash = footer.word(FOOTER_HASH, "footer hash")?;
    if hash != checksum.hash {
        let reason = format!("0x{hash:08x}, but the object has 0x{:08x}", checksum.hash);
        return Err(footer.error(FOOTER_HASH, "footer hash", reason));
    }
    let length = footer.size(FOOTER_CODE_BYTES, "code size")?;
    if length == 0 || length % DWORD_BYTES != 0 || length > checksum.offset {
        let reason = format!(
            "0x{length:x} bytes before a footer at 0x{:x}",
            checksum.offset
        );
        return Err(footer.error(FOOTER_CODE_BYTES, "code size", reason));
    }
    // Constants the code reads may follow it (GTA VI); the debug block comes after them.
    let data = footer.size(FOOTER_DATA_BYTES, "constant block size")?;
    let debug = length
        .next_multiple_of(DEBUG_ALIGNMENT)
        .checked_add(data)
        .map(|end| end.next_multiple_of(DEBUG_ALIGNMENT))
        .filter(|debug| *debug <= checksum.offset)
        .ok_or_else(|| footer.error(FOOTER_DATA_BYTES, "constant block size", "too large"))?;
    text.expect(debug, DEBUG_MAGIC, "debug block signature")?;
    text.part(0, length, "code")
}

/// Puts a program together from its object and the bytes from its first instruction on.
pub(super) fn program(
    object: &View<'_>,
    shader: AgcShader,
    text: &View<'_>,
) -> Result<AgcProgram, Error> {
    let checksum = checksum(object, &shader)?;
    let code = code(text, checksum)?;
    Ok(AgcProgram {
        object_offset: object.base,
        code_offset: code.base,
        shader,
        code: code.bytes().to_vec(),
        hash: checksum.hash,
    })
}
