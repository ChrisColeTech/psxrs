//! libSceImeDialog, the system's text-entry dialog. psxrs has no surface to show it on, and
//! text typed for the title would be an answer nobody gave, so `Init` with a parameter stops
//! by name (as the sign-in and browser dialogs' opens do); a null one is INVALID_ADDRESS. No
//! dialog ever runs: `GetStatus` is NONE (0), `GetResult` and `Term` NOT_IN_USE.
//!
//! `GetPanelSizeExtended(param *, extended *, u32 *width, u32 *height)` sizes the panel a
//! dialog with that parameter would have, after the parameter's type, options and languages
//! and the extended parameter's fields are checked: 793 wide (370 for numbers), 528 high (628
//! multi-line; a hidden key panel 168/268, 103/203 for basic Latin, 102 for numbers), doubled
//! with the over-2K option.
//!
//! reference-matched: rps5e `ps5hle/src/ime_dialog.rs:36-73,259-271,423-447,489-560` (codes,
//! valid masks, the sizes and their checks, the status life), `ime_common.rs:13-34,400-447`
//! (options, types, the 0x88-byte extended parameter and its checks); AnyPS5
//! `libSceImeDialog/Export.cpp:357-384` (NOT_IN_USE with no dialog). AnyPS5 answers 1920 x 1080
//! for any panel; rps5e's sizes per type are used.

use std::sync::Arc;

use crate::{Args, Registry, RegistryError, Value};

const LIB: &str = "libSceImeDialog";
const INVALID_TYPE: u64 = 0x80bc_0011;
const INVALID_LANGUAGES: u64 = 0x80bc_0012;
const INVALID_OPTION: u64 = 0x80bc_0015;
const INVALID_EXTENDED: u64 = 0x80bc_001c;
const INVALID_ADDRESS: u64 = 0x80bc_0031;
const NOT_IN_USE: u64 = 0x80bc_0107;
const TYPE_BASIC_LATIN: u32 = 1;
const TYPE_NUMBER: u32 = 4;
const OPTION_MULTILINE: u32 = 0x1;
const OPTION_EXT_KEYBOARD: u32 = 0x10;
const OPTION_OVER_2K: u32 = 0x4000;
const VALID_OPTIONS: u32 = 0x7bff;
const VALID_LANGUAGES: u64 = 0x1_ff1f_ffff;
const EXT_HIDE_KEY_PANEL: u32 = 0x400;
const EXT_VALID_OPTIONS: u32 = 0x5fde;
const EXT_REQUIRES_80: u32 = 0x4000;
const EXT_VALID_KEYBOARD_MODE: u32 = 0x1c00_0003;
const PARAM_BYTES: usize = 0x60;
const EXTENDED_BYTES: usize = 0x88;

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIB,
        "NUeBrN7hzf0",
        "sceImeDialogInit",
        2,
        Arc::new(|args| {
            if args.integer(0).unwrap_or(0) == 0 {
                return Ok(Value::Integer(INVALID_ADDRESS));
            }
            let detail = "no text-entry dialog can be shown, and no text typed for the title";
            Err(RegistryError::new(
                "Unimplemented",
                "sceImeDialogInit",
                detail,
            ))
        }),
    )?;
    let rows: [(&str, &str, usize, u64); 3] = [
        ("IADmD4tScBY", "sceImeDialogGetStatus", 0, 0),
        ("x01jxu+vxlc", "sceImeDialogGetResult", 1, NOT_IN_USE),
        ("gyTyVn+bXMw", "sceImeDialogTerm", 0, NOT_IN_USE),
    ];
    for (nid, name, arity, answer) in rows {
        let call = move |_: &dyn Args| Ok(Value::Integer(answer));
        registry.register_with_arity(LIB, nid, name, arity, Arc::new(call))?;
    }
    registry.register_with_arity(
        LIB,
        "CRD+jSErEJQ",
        "sceImeDialogGetPanelSizeExtended",
        4,
        Arc::new(|args| panel_size(args).map(Value::Integer)),
    )
}

fn panel_size(args: &dyn Args) -> Result<u64, RegistryError> {
    let value = |index| args.integer(index).unwrap_or(0);
    let (param, extended, width, height) = (value(0), value(1), value(2), value(3));
    if param == 0 || width == 0 || height == 0 {
        return Ok(INVALID_ADDRESS);
    }
    let mut bytes = [0u8; PARAM_BYTES];
    args.read_memory(param, &mut bytes)?;
    let word =
        |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    let (kind, option) = (word(4), word(0x20));
    let languages = u64::from(word(8)) | u64::from(word(12)) << 32;
    if kind > TYPE_NUMBER {
        return Ok(INVALID_TYPE);
    }
    if option & !VALID_OPTIONS != 0 {
        return Ok(INVALID_OPTION);
    }
    if languages & !VALID_LANGUAGES != 0 {
        return Ok(INVALID_LANGUAGES);
    }
    let hidden_keys = match extended {
        0 => false,
        _ => match extended_option(args, extended)? {
            Some(ext) => option & OPTION_EXT_KEYBOARD != 0 && ext & EXT_HIDE_KEY_PANEL != 0,
            None => return Ok(INVALID_EXTENDED),
        },
    };
    let multiline = option & OPTION_MULTILINE != 0;
    let (wide, high) = match kind {
        TYPE_NUMBER => (370, if hidden_keys { 102 } else { 522 }),
        TYPE_BASIC_LATIN if hidden_keys => (793, if multiline { 203 } else { 103 }),
        _ if hidden_keys => (793, if multiline { 268 } else { 168 }),
        _ => (793, if multiline { 628 } else { 528 }),
    };
    let scale = if option & OPTION_OVER_2K != 0 {
        2u32
    } else {
        1
    };
    args.write_memory(width, &(wide * scale).to_le_bytes())?;
    args.write_memory(height, &(high * scale).to_le_bytes())?;
    Ok(0)
}

/// The extended parameter's option word when the parameter is valid.
fn extended_option(args: &dyn Args, address: u64) -> Result<Option<u32>, RegistryError> {
    let mut bytes = [0u8; EXTENDED_BYTES];
    args.read_memory(address, &mut bytes)?;
    let word =
        |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    let option = word(0);
    let valid = option & !EXT_VALID_OPTIONS == 0
        && (option & EXT_REQUIRES_80 == 0 || option & 0x80 != 0)
        && word(0x28) <= 3
        && word(0x40) <= 7
        && word(0x44) & !EXT_VALID_KEYBOARD_MODE == 0
        && bytes[0x48..0x48 + 60].iter().all(|byte| *byte == 0);
    Ok(valid.then_some(option))
}
