//! A mounted directory's parameters: `sceSaveDataSetParam` and `sceSaveDataGetParam`, kept in
//! its `sce_sys/param.sfo`. Parameter types: 0 all (the 1,328-byte structure), 1 title,
//! 2 subtitle, 3 detail, 4 the user parameter, 5 the modification time (read only).
//! reference-matched: shadPS4Plus `save_data/savedata.cpp:1013-1085` (get: the type and
//! buffer checks, a string cut to the buffer with its terminator, the size written) and
//! `:1412-1456` (set). A directory mounted read-only refuses a set with BAD_MOUNTED, as the
//! reference's icon write does; a structure of another size is PARAMETER where the reference
//! asserts.

use super::layout::{modified, mounted_argument, read_fields, write_fields};
use super::param::{self, DETAIL, DETAIL_BYTES, PARAM_BYTES, SUBTITLE, TITLE, TITLE_BYTES};
use super::sfo::Field;
use super::{BAD_MOUNTED, Function, PARAMETER, Saves};
use crate::{Args, RegistryError};

const TYPE_ALL: u64 = 0;
const TYPE_USER_PARAM: u64 = 4;
const TYPE_MTIME: u64 = 5;

fn text_key(kind: u64) -> Option<(&'static str, usize)> {
    match kind {
        1 => Some((TITLE, TITLE_BYTES)),
        2 => Some((SUBTITLE, TITLE_BYTES)),
        3 => Some((DETAIL, DETAIL_BYTES)),
        _ => None,
    }
}

/// `sceSaveDataSetParam(mount point, type, buffer, size)`.
fn set(args: &dyn Args, saves: &Saves) -> Result<u64, RegistryError> {
    const NAME: &str = "sceSaveDataSetParam";
    let argument = |index: usize| args.integer(index).unwrap_or(0);
    let (kind, buffer, size) = (argument(1) & 0xffff_ffff, argument(2), argument(3) as usize);
    if kind > TYPE_USER_PARAM || buffer == 0 || (kind == TYPE_ALL && size != PARAM_BYTES) {
        return Ok(PARAMETER);
    }
    let (path, read_only) = match mounted_argument(args, saves, NAME)? {
        Ok(mounted) => mounted,
        Err(code) => return Ok(code),
    };
    if read_only {
        return Ok(BAD_MOUNTED);
    }
    let mut fields = read_fields(NAME, &path)?;
    if kind == TYPE_ALL {
        let mut guest = vec![0u8; PARAM_BYTES];
        args.read_memory(buffer, &mut guest)?;
        param::from_guest(&mut fields, &guest);
    } else if let Some((key, capacity)) = text_key(kind) {
        // the string ends at its terminator, the caller's size or the slot, whichever is first
        let mut guest = vec![
            0u8;
            if size == 0 {
                capacity
            } else {
                size.min(capacity)
            }
        ];
        let mut read = 0;
        while read < guest.len() {
            args.read_memory(buffer + read as u64, &mut guest[read..read + 1])?;
            if guest[read] == 0 {
                break;
            }
            read += 1;
        }
        param::set_text(&mut fields, key, &param::c_string(&guest[..read]));
    } else {
        let mut value = [0u8; 4];
        args.read_memory(buffer, &mut value)?;
        let field = Field::Integer(u32::from_le_bytes(value));
        fields.insert(param::USER_PARAM.to_owned(), field);
    }
    write_fields(NAME, &path, &fields)?;
    Ok(0)
}

/// `sceSaveDataGetParam(mount point, type, buffer, size, got size)`.
fn get(args: &dyn Args, saves: &Saves) -> Result<u64, RegistryError> {
    const NAME: &str = "sceSaveDataGetParam";
    let argument = |index: usize| args.integer(index).unwrap_or(0);
    let (kind, buffer, size) = (argument(1) & 0xffff_ffff, argument(2), argument(3) as usize);
    if kind > TYPE_MTIME || buffer == 0 || (kind == TYPE_ALL && size != PARAM_BYTES) {
        return Ok(PARAMETER);
    }
    let (path, _) = match mounted_argument(args, saves, NAME)? {
        Ok(mounted) => mounted,
        Err(code) => return Ok(code),
    };
    let fields = read_fields(NAME, &path)?;
    let bytes = if kind == TYPE_ALL {
        param::to_guest(&fields, modified(&path))
    } else if let Some((key, _)) = text_key(kind) {
        if size == 0 {
            return Ok(PARAMETER);
        }
        let text = param::text(&fields, key).as_bytes();
        let mut bytes = text[..text.len().min(size - 1)].to_vec();
        bytes.push(0);
        bytes
    } else if kind == TYPE_USER_PARAM {
        param::user_param(&fields).to_le_bytes().to_vec()
    } else {
        modified(&path).to_le_bytes().to_vec()
    };
    args.write_memory(buffer, &bytes)?;
    if argument(4) != 0 {
        args.write_memory(argument(4), &(bytes.len() as u64).to_le_bytes())?;
    }
    Ok(0)
}

pub(crate) const FUNCTIONS: [(&str, &str, Function); 2] = [
    ("85zul--eGXs", "sceSaveDataSetParam", set),
    ("XgvSuIdnMlw", "sceSaveDataGetParam", get),
];
