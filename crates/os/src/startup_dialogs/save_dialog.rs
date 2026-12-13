//! Diagnostic shape of a PS4 save dialog Open. No payload pointers are followed.
//! Only fixed-size ABI records are read, and no guest values are retained.

use crate::Args;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

// reference-matched 64-bit ABI. The directory array is only queried for mapping,
// never walked. The query budget is a diagnostic bound, not a console limit.
const BASE: u64 = 48;
const REQUEST: u64 = 152;
const ITEMS: u64 = 96;
const NEW_ITEM: u64 = 56;
const MAX_SLOTS: u32 = 256;
const LIMIT: usize = 4;
type Read<T> = Result<T, &'static str>;

pub(super) struct Probe(AtomicUsize);

impl Probe {
    pub fn new() -> Self {
        Self::configured(std::env::var("PSXRS_DIAG_SAVE").ok().as_deref())
    }

    fn configured(setting: Option<&str>) -> Self {
        let budget = if setting == Some("1") { LIMIT } else { 0 };
        Self(AtomicUsize::new(budget))
    }

    fn line(&self, args: &dyn Args, address: u64) -> Option<String> {
        let left = self
            .0
            .try_update(Relaxed, Relaxed, |n| n.checked_sub(1))
            .ok()?;
        let n = LIMIT - left + 1;
        let shape = decode(args, address).unwrap_or_else(|why| format!("unknown={why}"));
        Some(format!("save-dialog sample={n}/{LIMIT} {shape}\n"))
    }

    pub fn observe(&self, args: &dyn Args, address: u64) {
        if let Some(line) = self.line(args, address) {
            let _ = std::io::stderr().lock().write_all(line.as_bytes());
        }
    }
}

struct Record<'a> {
    args: &'a dyn Args,
    address: u64,
    size: u64,
}

impl<'a> Record<'a> {
    fn at(args: &'a dyn Args, address: u64, size: u64) -> Read<Self> {
        if address == 0 || address.checked_add(size).is_none() {
            return Err("invalid-pointer");
        }
        if !args.is_mapped(address, size).map_err(|_| "query-failed")? {
            return Err("unmapped");
        }
        Ok(Self {
            args,
            address,
            size,
        })
    }

    fn field<const N: usize>(&self, offset: u64) -> Read<[u8; N]> {
        let end = offset.checked_add(N as u64).ok_or("truncated")?;
        if end > self.size {
            return Err("truncated");
        }
        let mut bytes = [0; N];
        // `at` checked the entire span. Mapping alone does not guarantee readability.
        self.args
            .read_memory(self.address + offset, &mut bytes)
            .map_err(|_| "unreadable")?;
        Ok(bytes)
    }

    fn word(&self, offset: u64) -> Read<u32> {
        self.field(offset).map(u32::from_le_bytes)
    }

    fn wide(&self, offset: u64) -> Read<u64> {
        self.field(offset).map(u64::from_le_bytes)
    }
}

fn items(args: &dyn Args, address: u64) -> Read<String> {
    if address == 0 {
        return Ok("absent".into());
    }
    let item = Record::at(args, address, ITEMS)?;
    let dirs = item.wide(16)?;
    let slots = item.word(24)?;
    let span = match slots {
        0 => "empty",
        n if n > MAX_SLOTS => "over-budget",
        n => match Record::at(args, dirs, u64::from(n) * 32) {
            Ok(_) => "mapped",
            Err(reason) => reason,
        },
    };
    let new = item.wide(32)?;
    let new_item = if new == 0 {
        "absent".to_owned()
    } else {
        match Record::at(args, new, NEW_ITEM) {
            Ok(record) => format!(
                "present new_title={} new_icon={} icon_size_set={}",
                record.wide(0)? != 0,
                record.wide(8)? != 0,
                record.wide(16)? != 0
            ),
            Err(why) => why.to_owned(),
        }
    };
    let focus = item.word(40)?;
    let style = item.word(56)?;
    let title = item.wide(8)? != 0;
    let named = item.wide(48)? != 0;
    Ok(format!(
        "present title_id_set={title} dirs={} slots={slots} span={span} new={new_item} \
         focus={focus} focus_dir_set={named} style={style}",
        dirs != 0
    ))
}

fn detail(args: &dyn Args, mode: u32, pointers: [u64; 4]) -> Read<String> {
    let parameter = |i: usize, size| Record::at(args, pointers[i], size);
    match mode {
        1 => Ok("list".into()),
        2 => {
            let user = parameter(0, 48)?;
            Ok(format!(
                "user buttons={} type={} text_set={}",
                user.word(0)?,
                user.word(4)?,
                user.wide(8)? != 0
            ))
        }
        3 => Ok(format!("system type={}", parameter(1, 48)?.word(0)?)),
        4 => parameter(2, 36).map(|_| "error".into()),
        5 => {
            let bar = parameter(3, 48)?;
            Ok(format!(
                "progress type={} system={} text_set={}",
                bar.word(0)?,
                bar.word(16)?,
                bar.wide(8)? != 0
            ))
        }
        _ => Err("unknown-mode"),
    }
}

fn describe(value: Read<String>) -> String {
    value.unwrap_or_else(str::to_owned)
}

fn decode(args: &dyn Args, address: u64) -> Read<String> {
    let request = Record::at(args, address, REQUEST)?;
    if request.wide(0)? != BASE || u64::from(request.word(48)?) != REQUEST {
        return Err("size");
    }
    let mode = request.word(52)?;
    let display = request.word(56)?;
    if !(1..=5).contains(&mode) || !(1..=3).contains(&display) {
        return Err("mode-or-display");
    }
    let animation = request.wide(64)? != 0;
    let items = describe(items(args, request.wide(72)?));
    let [a, b, c, d] = [80, 88, 96, 104].map(|at| request.wide(at));
    let params = [a?, b?, c?, d?];
    let [user, system, error, progress] = params.map(|p| p != 0);
    let user_data = request.wide(112)? != 0;
    let option = match request.wide(120)? {
        0 => "absent".into(),
        p => describe(
            Record::at(args, p, 36)
                .and_then(|o| o.word(0))
                .map(|v| v.to_string()),
        ),
    };
    let detail = describe(detail(args, mode, params));
    Ok(format!(
        "mode={mode} display={display} animation={animation} user={user} system={system} \
         error={error} progress={progress} user_data_set={user_data} option_back={option} \
         detail={detail} items={items}"
    ))
}

#[cfg(test)]
#[path = "tests/save_dialog.rs"]
mod tests;
