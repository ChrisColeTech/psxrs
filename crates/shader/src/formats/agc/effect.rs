use super::elf;
use super::view::View;
use crate::constants::agc::{
    CHUNK_AGC, CHUNK_ELFS, CHUNK_HEADER_BYTES, CHUNK_PARTS, PART_BYTES, RIFF_FORM,
    RIFF_HEADER_BYTES, RIFF_MAGIC,
};
use crate::model::{AgcEffect, AgcProgram, AgcStage, Error};

/// The body of the one `agc ` chunk. An odd chunk is followed by a padding byte.
fn chunk<'a>(riff: &View<'a>) -> Result<View<'a>, Error> {
    let mut found = None;
    let mut offset = RIFF_HEADER_BYTES;
    while offset < riff.len() {
        let length = riff.size(offset + 4, "chunk size")?;
        let start = offset + CHUNK_HEADER_BYTES;
        let body = riff.part(start, length, "chunk")?;
        if riff.part(offset, CHUNK_AGC.len(), "chunk tag")?.bytes() == CHUNK_AGC {
            if found.is_some() {
                return Err(riff.error(offset, "agc chunk", "the chunk occurs twice"));
            }
            found = Some(body);
        }
        offset = (start + length).next_multiple_of(2);
    }
    found.ok_or_else(|| riff.error(RIFF_HEADER_BYTES, "agc chunk", "the chunk is missing"))
}

/// The chunk's parts, which must follow its table without gaps and end where it does.
fn parts<'a>(chunk: &View<'a>) -> Result<Vec<View<'a>>, Error> {
    let mut expected = CHUNK_PARTS * PART_BYTES;
    let mut parts = Vec::new();
    for index in 0..CHUNK_PARTS {
        let entry = index * PART_BYTES;
        let start = chunk.size(entry, "agc part offset")?;
        if start != expected {
            let text = format!("0x{start:x}, not 0x{expected:x}");
            return Err(chunk.error(entry, "agc part offset", text));
        }
        let length = chunk.size(entry + 4, "agc part size")?;
        parts.push(chunk.part(start, length, "agc part")?);
        expected = start + length;
    }
    if expected != chunk.len() {
        let text = format!("the parts end at 0x{expected:x} of 0x{:x}", chunk.len());
        return Err(chunk.error(expected, "agc chunk", text));
    }
    Ok(parts)
}

fn stage(part: &View<'_>, stage: AgcStage) -> Result<AgcProgram, Error> {
    let program = elf::read(part)?;
    if program.shader.stage == stage {
        return Ok(program);
    }
    let text = format!("{:?}, not {stage:?}", program.shader.stage);
    Err(part.error(0, "stage", text))
}

/// Reads the PS5 programs of a RIFF `SHDR` file, which has a chunk per platform.
pub(crate) fn read_effect(file: &str, bytes: &[u8]) -> Result<AgcEffect, Error> {
    let view = View::new(file, bytes);
    view.expect(0, RIFF_MAGIC, "RIFF signature")?;
    view.expect(CHUNK_HEADER_BYTES, RIFF_FORM, "RIFF form")?;
    let length = view.size(4, "RIFF size")?;
    if length + CHUNK_HEADER_BYTES != view.len() {
        let text = format!("0x{length:x} in a file of 0x{:x} bytes", view.len());
        return Err(view.error(4, "RIFF size", text));
    }
    let parts = parts(&chunk(&view)?)?;
    let [vertex, pixel] = CHUNK_ELFS.map(|index| parts[index]);
    Ok(AgcEffect {
        vertex: stage(&vertex, AgcStage::Geometry)?,
        pixel: stage(&pixel, AgcStage::Pixel)?,
    })
}
