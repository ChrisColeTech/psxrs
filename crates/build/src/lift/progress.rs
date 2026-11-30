//! Line-by-line progress on stderr in nxrs-build's machine form, `@progress\t<stage>\t<done>\t<total>`,
//! so a long build shows it is alive and a launcher can read it.

use crate::constants::words;

pub fn report(stage: &str, done: usize, total: usize) {
    eprintln!("{}\t{stage}\t{done}\t{total}", words::PROGRESS);
}
