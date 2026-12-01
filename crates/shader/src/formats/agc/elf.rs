use super::view::View;
use super::{footer, object};
use crate::constants::agc::{
    ELF_IDENT, ELF_IDENT_OFFSET, ELF_MACHINE, ELF_MACHINE_AMDGPU, ELF_MAGIC, ELF_SECTION_COUNT,
    ELF_SECTION_NAMES, ELF_SECTION_SIZE, ELF_SECTIONS, SECTION_BYTES, SECTION_HEADER,
    SECTION_LENGTH, SECTION_OFFSET, SECTION_TEXT,
};
use crate::model::{AgcProgram, Error};

/// The file bytes of the section whose header is the `index`th.
fn contents<'a>(elf: &View<'a>, headers: &View<'a>, index: usize) -> Result<View<'a>, Error> {
    let header = headers.part(index * SECTION_BYTES, SECTION_BYTES, "section header")?;
    let offset = header.wide_size(SECTION_OFFSET, "section offset")?;
    let length = header.wide_size(SECTION_LENGTH, "section size")?;
    elf.part(offset, length, "section")
}

/// The one section with this name.
fn section<'a>(
    elf: &View<'a>,
    headers: &View<'a>,
    names: &View<'a>,
    wanted: &'static str,
) -> Result<View<'a>, Error> {
    let mut found = None;
    for index in 0..headers.len() / SECTION_BYTES {
        let start = headers.size(index * SECTION_BYTES, "section name")?;
        let rest = names.bytes().get(start..).ok_or_else(|| {
            let text = format!("0x{start:x} is past the section names");
            headers.error(index * SECTION_BYTES, "section name", text)
        })?;
        if rest.split(|byte| *byte == 0).next() != Some(wanted.as_bytes()) {
            continue;
        }
        if found.is_some() {
            return Err(elf.error(0, wanted, "the section occurs twice"));
        }
        found = Some(contents(elf, headers, index)?);
    }
    found.ok_or_else(|| elf.error(0, wanted, "the section is missing"))
}

pub(super) fn read(elf: &View<'_>) -> Result<AgcProgram, Error> {
    elf.expect(0, ELF_MAGIC, "ELF signature")?;
    elf.expect(ELF_IDENT_OFFSET, &ELF_IDENT, "ELF class and byte order")?;
    let machine = elf.half(ELF_MACHINE, "ELF machine")?;
    if machine != ELF_MACHINE_AMDGPU {
        let text = format!("{machine}, not AMDGPU ({ELF_MACHINE_AMDGPU})");
        return Err(elf.error(ELF_MACHINE, "ELF machine", text));
    }
    let size = usize::from(elf.half(ELF_SECTION_SIZE, "section header size")?);
    if size != SECTION_BYTES {
        let text = format!("{size}, not {SECTION_BYTES}");
        return Err(elf.error(ELF_SECTION_SIZE, "section header size", text));
    }
    let count = usize::from(elf.half(ELF_SECTION_COUNT, "section count")?);
    let start = elf.wide_size(ELF_SECTIONS, "section headers")?;
    let headers = elf.part(start, count * SECTION_BYTES, "section headers")?;
    let names = usize::from(elf.half(ELF_SECTION_NAMES, "section names index")?);
    let names = contents(elf, &headers, names)?;
    let object = section(elf, &headers, &names, SECTION_HEADER)?;
    let text = section(elf, &headers, &names, SECTION_TEXT)?;
    let shader = object::read(&object)?;
    if shader.shader_bytes != text.len() {
        let reason = format!("{} bytes, not {}", text.len(), shader.shader_bytes);
        return Err(text.error(0, SECTION_TEXT, reason));
    }
    footer::program(&object, shader, &text)
}

/// Reads an `.ags` file: an ELF with one program.
pub(crate) fn read_elf(file: &str, bytes: &[u8]) -> Result<AgcProgram, Error> {
    read(&View::new(file, bytes))
}
