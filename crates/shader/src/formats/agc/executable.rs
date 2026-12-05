use std::collections::{BTreeMap, HashSet};

use super::view::View;
use super::{footer, object};
use crate::constants::agc::{FOOTER_HASH, FOOTER_MAGIC, OBJECT_SIGNATURE};
use crate::model::{AgcProgram, AgcPrograms, Error};

/// Finds the programs an executable or archive holds. Objects and code are stored apart, and
/// the pointer between them is set at run time, so an object is matched to the footers that
/// have its hash at the offset it states. Copies of a program match together, and must be
/// identical. An object without a footer is an error, and so is a footer without an object,
/// unless an object of a stage this reader doesn't read may own it.
pub(crate) fn find_programs(file: &str, bytes: &[u8]) -> Result<AgcPrograms, Error> {
    let view = View::new(file, bytes);
    // Footers by their hash, so that each object only looks at its own.
    let mut footers: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for end in memchr::memmem::find_iter(bytes, FOOTER_MAGIC) {
        let hash = view.word(end + FOOTER_HASH, "footer hash")?;
        footers.entry(hash).or_default().push(end);
    }
    let mut unused: HashSet<usize> = footers.values().flatten().copied().collect();
    let mut found = AgcPrograms::default();
    for start in memchr::memmem::find_iter(bytes, OBJECT_SIGNATURE) {
        let header = view.part(start, view.len() - start, "shader object")?;
        if let Some(stage) = object::unread_stage(&header)? {
            found.unread.push((start, stage));
            continue;
        }
        let shader = object::read(&header)?;
        let checksum = footer::checksum(&header, &shader)?;
        let mut program: Option<AgcProgram> = None;
        let ends = footers.get(&checksum.hash).map_or(&[][..], Vec::as_slice);
        for end in ends {
            let Some(first) = end.checked_sub(checksum.offset) else {
                continue;
            };
            let text = view.part(first, shader.shader_bytes, "shader")?;
            let candidate = footer::program(&header, shader.clone(), &text)?;
            unused.remove(end);
            match &program {
                Some(known) if known.code != candidate.code => {
                    let hash = checksum.hash;
                    let reason = format!("two different programs have hash 0x{hash:08x}");
                    return Err(text.error(0, "code", reason));
                }
                Some(_) => {}
                None => program = Some(candidate),
            }
        }
        found.programs.push(program.ok_or_else(|| {
            let reason = format!("no footer has hash 0x{:08x}", checksum.hash);
            header.error(0, "program checksum", reason)
        })?);
    }
    if unused.len() > found.unread.len()
        && let Some(offset) = unused.iter().copied().min()
    {
        return Err(view.error(offset, "footer", "no shader object has its hash"));
    }
    found.unmatched_footers = unused.len();
    Ok(found)
}
