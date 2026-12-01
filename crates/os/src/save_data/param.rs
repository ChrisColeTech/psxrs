//! What a save directory says about itself: its `param.sfo` keys, and the guest's
//! `SceSaveDataParam` (1,328 bytes: title 128, subtitle 128, detail 1,024, the user parameter,
//! the modification time). reference-matched: shadPS4Plus `save_data/savedata.h:17-52`,
//! `savedata.cpp:511-526` and `save_instance.cpp:71-95` (the keys of a new directory, the
//! default title, the block count as eight bytes).

use super::sfo::{Field, Fields};

pub(crate) const PARAM_BYTES: usize = 1328;
pub(crate) const TITLE_BYTES: usize = 128;
pub(crate) const DETAIL_BYTES: usize = 1024;
const SUBTITLE_AT: usize = 128;
const DETAIL_AT: usize = 256;
const USER_PARAM_AT: usize = 1280;
const MTIME_AT: usize = 1288;
/// A block of save data is 32 KiB; a directory holds between 96 and 32,768 of them.
pub(crate) const BLOCK_BYTES: u64 = 32_768;
pub(crate) const BLOCKS_MIN: u64 = 96;
pub(crate) const BLOCKS_MAX: u64 = 32_768;
const DEFAULT_TITLE: &str = "Saved Data";

pub(crate) const TITLE: &str = "MAINTITLE";
pub(crate) const SUBTITLE: &str = "SUBTITLE";
pub(crate) const DETAIL: &str = "DETAIL";
pub(crate) const USER_PARAM: &str = "SAVEDATA_LIST_PARAM";
const BLOCKS: &str = "SAVEDATA_BLOCKS";

/// The keys of a directory that was just created.
pub(crate) fn created(directory: &str, title_id: &str, blocks: u64) -> Fields {
    let text = |value: &str, capacity: usize| Field::Text(value.to_owned(), capacity as u32);
    Fields::from([
        ("ACCOUNT_ID".to_owned(), Field::Binary(vec![0; 8])),
        (TITLE.to_owned(), text(DEFAULT_TITLE, TITLE_BYTES)),
        (SUBTITLE.to_owned(), text("", TITLE_BYTES)),
        (DETAIL.to_owned(), text("", DETAIL_BYTES)),
        ("SAVEDATA_DIRECTORY".to_owned(), text(directory, 32)),
        (USER_PARAM.to_owned(), Field::Integer(0)),
        ("TITLE_ID".to_owned(), text(title_id, 12)),
        (
            BLOCKS.to_owned(),
            Field::Binary(blocks.clamp(BLOCKS_MIN, BLOCKS_MAX).to_le_bytes().to_vec()),
        ),
    ])
}

pub(crate) fn text<'a>(fields: &'a Fields, key: &str) -> &'a str {
    match fields.get(key) {
        Some(Field::Text(value, _)) => value,
        _ => "",
    }
}

pub(crate) fn user_param(fields: &Fields) -> u32 {
    match fields.get(USER_PARAM) {
        Some(Field::Integer(value)) => *value,
        _ => 0,
    }
}

/// The directory's size in blocks; a directory that does not say holds the most.
pub(crate) fn blocks(fields: &Fields) -> u64 {
    match fields.get(BLOCKS) {
        Some(Field::Binary(bytes)) if bytes.len() == 8 => {
            let mut value = [0u8; 8];
            value.copy_from_slice(bytes);
            u64::from_le_bytes(value)
        }
        _ => BLOCKS_MAX,
    }
}

/// Sets a text key, cut to what its slot holds.
pub(crate) fn set_text(fields: &mut Fields, key: &str, value: &str) {
    let capacity = if key == DETAIL {
        DETAIL_BYTES
    } else {
        TITLE_BYTES
    };
    let mut end = value.len().min(capacity - 1);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    let field = Field::Text(value[..end].to_owned(), capacity as u32);
    fields.insert(key.to_owned(), field);
}

/// The guest's `SceSaveDataParam` for these keys.
pub(crate) fn to_guest(fields: &Fields, modified: u64) -> Vec<u8> {
    let mut bytes = vec![0u8; PARAM_BYTES];
    for (key, at) in [(TITLE, 0), (SUBTITLE, SUBTITLE_AT), (DETAIL, DETAIL_AT)] {
        let value = text(fields, key).as_bytes();
        bytes[at..at + value.len()].copy_from_slice(value);
    }
    bytes[USER_PARAM_AT..USER_PARAM_AT + 4].copy_from_slice(&user_param(fields).to_le_bytes());
    bytes[MTIME_AT..MTIME_AT + 8].copy_from_slice(&modified.to_le_bytes());
    bytes
}

/// A NUL-terminated string in `bytes`, lossily decoded.
pub(crate) fn c_string(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|byte| *byte == 0);
    String::from_utf8_lossy(&bytes[..end.unwrap_or(bytes.len())]).into_owned()
}

/// Takes the title, subtitle, detail and user parameter of a guest `SceSaveDataParam`.
pub(crate) fn from_guest(fields: &mut Fields, guest: &[u8]) {
    let slots = [
        (TITLE, 0, SUBTITLE_AT),
        (SUBTITLE, SUBTITLE_AT, DETAIL_AT),
        (DETAIL, DETAIL_AT, USER_PARAM_AT),
    ];
    for (key, from, to) in slots {
        set_text(fields, key, &c_string(&guest[from..to]));
    }
    let mut value = [0u8; 4];
    value.copy_from_slice(&guest[USER_PARAM_AT..USER_PARAM_AT + 4]);
    fields.insert(
        USER_PARAM.to_owned(),
        Field::Integer(u32::from_le_bytes(value)),
    );
}
