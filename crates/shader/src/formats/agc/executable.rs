use std::collections::HashSet;

use super::view::View;
use super::{footer, object};
use crate::constants::agc::{FOOTER_HASH, FOOTER_MAGIC, OBJECT_SIGNATURE};
use crate::model::{AgcProgram, Error};

/// Finds the programs an executable holds. Objects and code are stored apart, and the pointer
/// between them is set at run time, so an object is matched to the footers that have its hash
/// at the offset it states. Copies of a program match together, and must be identical. An
/// object without a footer, or a footer without an object, is an error.
pub(crate) fn find_programs(file: &str, bytes: &[u8]) -> Result<Vec<AgcProgram>, Error> {
    let view = View::new(file, bytes);
    let footers: Vec<usize> = memchr::memmem::find_iter(bytes, FOOTER_MAGIC).collect();
    let mut unused: HashSet<usize> = footers.iter().copied().collect();
    let mut programs = Vec::new();
    for start in memchr::memmem::find_iter(bytes, OBJECT_SIGNATURE) {
        let header = view.part(start, view.len() - start, "shader object")?;
        let shader = object::read(&header)?;
        let checksum = footer::checksum(&header, &shader)?;
        let mut found: Option<AgcProgram> = None;
        for end in &footers {
            let Some(first) = end.checked_sub(checksum.offset) else {
                continue;
            };
            let hash = view.word(end + FOOTER_HASH, "footer hash")?;
            if hash != checksum.hash {
                continue;
            }
            let text = view.part(first, shader.shader_bytes, "shader")?;
            let candidate = footer::program(&header, shader.clone(), &text)?;
            unused.remove(end);
            match &found {
                Some(program) if program.code != candidate.code => {
                    let reason = format!("two different programs have hash 0x{hash:08x}");
                    return Err(text.error(0, "code", reason));
                }
                Some(_) => {}
                None => found = Some(candidate),
            }
        }
        programs.push(found.ok_or_else(|| {
            let reason = format!("no footer has hash 0x{:08x}", checksum.hash);
            header.error(0, "program checksum", reason)
        })?);
    }
    if let Some(offset) = unused.into_iter().min() {
        return Err(view.error(offset, "footer", "no shader object has its hash"));
    }
    Ok(programs)
}
