use iced_x86::{Decoder, DecoderOptions, Instruction};

use crate::{JumpTable, TranslateError};

#[derive(Clone, Debug)]
pub struct DecodedFunction {
    pub name: String,
    pub start: u64,
    pub end: u64,
    pub bytes: Vec<u8>,
    /// The module's virtual image from `image_base`, shared by all its functions: jump tables
    /// are read from it.
    pub image_base: u64,
    pub image: std::sync::Arc<[u8]>,
    pub instructions: Vec<Instruction>,
    /// The jump tables the loader proved, when it did the analysis: their cases are the ones it
    /// decoded and rooted, so a switch has no case without code.
    pub tables: Option<Vec<JumpTable>>,
}

impl DecodedFunction {
    /// Attaches the loader's proven tables, at relocated addresses.
    pub fn with_tables(mut self, tables: Vec<JumpTable>) -> Self {
        self.tables = Some(tables);
        self
    }

    /// The loader's tables, or without them the ones recognised in this function alone.
    pub fn jump_tables(&self) -> Vec<JumpTable> {
        self.tables
            .clone()
            .unwrap_or_else(|| crate::recognize_jump_tables(self))
    }

    /// Attaches the module's virtual image (starting at the relocated `image_base`).
    pub fn with_image(mut self, image_base: u64, image: std::sync::Arc<[u8]>) -> Self {
        self.image_base = image_base;
        self.image = image;
        self
    }
}

pub fn decode_function(
    name: impl Into<String>,
    bytes: &[u8],
    start: u64,
    end: u64,
) -> Result<DecodedFunction, TranslateError> {
    if end.checked_sub(start) != Some(bytes.len() as u64) {
        return Err(TranslateError::new(
            start,
            "boundary",
            format!("range does not match {} input bytes", bytes.len()),
        ));
    }
    decode_function_in_image(name, bytes, start, start, end)
}

pub fn decode_function_in_image(
    name: impl Into<String>,
    image: &[u8],
    image_base: u64,
    start: u64,
    end: u64,
) -> Result<DecodedFunction, TranslateError> {
    let expected = end.checked_sub(start).ok_or_else(|| {
        TranslateError::new(start, "boundary", format!("end {end:#x} precedes start"))
    })?;
    let offset = start
        .checked_sub(image_base)
        .ok_or_else(|| TranslateError::new(start, "boundary", "function precedes image"))?;
    let offset = usize::try_from(offset)
        .map_err(|_| TranslateError::new(start, "boundary", "image offset is too large"))?;
    let byte_end = offset
        .checked_add(expected as usize)
        .ok_or_else(|| TranslateError::new(start, "boundary", "function byte range overflows"))?;
    let bytes = image
        .get(offset..byte_end)
        .ok_or_else(|| TranslateError::new(start, "boundary", "function extends beyond image"))?;
    if expected != bytes.len() as u64 {
        return Err(TranslateError::new(
            start,
            "boundary",
            format!("range has {expected} bytes but input has {}", bytes.len()),
        ));
    }
    let mut decoder = Decoder::with_ip(64, bytes, start, DecoderOptions::NONE);
    let mut instructions = Vec::new();
    while decoder.can_decode() {
        let instruction = decoder.decode();
        if instruction.is_invalid() {
            return Err(TranslateError::new(
                instruction.ip(),
                "opcode",
                "invalid or truncated instruction",
            ));
        }
        if instruction.next_ip() > end {
            return Err(TranslateError::new(
                instruction.ip(),
                "boundary",
                format!(
                    "instruction ends at {:#x}, beyond {end:#x}",
                    instruction.next_ip()
                ),
            ));
        }
        instructions.push(instruction);
    }
    if decoder.ip() != end {
        return Err(TranslateError::new(
            decoder.ip(),
            "boundary",
            format!("decoder stopped before {end:#x}"),
        ));
    }
    Ok(DecodedFunction {
        name: name.into(),
        start,
        end,
        bytes: bytes.to_vec(),
        image_base,
        image: image.into(),
        instructions,
        tables: None,
    })
}

pub fn decode_instruction_extents(
    name: impl Into<String>,
    start: u64,
    extents: &[(u64, Vec<u8>)],
    bias: u64,
) -> Result<DecodedFunction, TranslateError> {
    let relocated_start = start
        .checked_add(bias)
        .ok_or_else(|| TranslateError::new(start, "module bias", "function address overflows"))?;
    let mut instructions = Vec::with_capacity(extents.len());
    let mut bytes = Vec::new();
    for (address, raw) in extents {
        let ip = address.checked_add(bias).ok_or_else(|| {
            TranslateError::new(*address, "module bias", "instruction address overflows")
        })?;
        let mut decoder = Decoder::with_ip(64, raw, ip, DecoderOptions::NONE);
        let instruction = decoder.decode();
        if instruction.is_invalid() || instruction.len() != raw.len() || decoder.can_decode() {
            return Err(TranslateError::new(
                *address,
                "instruction extent",
                format!("{} bytes do not contain exactly one instruction", raw.len()),
            ));
        }
        bytes.extend_from_slice(raw);
        instructions.push(instruction);
    }
    let end = instructions
        .last()
        .map_or(relocated_start, iced_x86::Instruction::next_ip);
    Ok(DecodedFunction {
        name: name.into(),
        start: relocated_start,
        end,
        bytes,
        image_base: 0,
        image: std::sync::Arc::from(Vec::new()),
        instructions,
        tables: None,
    })
}
