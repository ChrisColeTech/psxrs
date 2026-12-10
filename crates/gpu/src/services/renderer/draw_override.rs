//! **Diagnostic, never for play.** `PSXRS_DIAG_DRAW_OVERRIDE=<hash>[,<hash>...]:<flag>[+<flag>]`
//! changes the fixed-function state of every draw whose vertex or pixel program's hash is
//! listed, to bisect a draw that does not land (docs/16 §5.1): `nocull` draws both faces,
//! `nostencil` turns the stencil test off, `depthalways` makes the depth test always pass,
//! `nodepthwrite` stops its depth writes, `flip` swaps its front face. The console runs none of
//! these; a run with the switch is a bisect, never a picture to keep.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

use ash::vk;

use crate::constants::draw_trace::DRAW_OVERRIDE_ENV;
use crate::model::pipeline_state::{DepthTest, Raster};

/// The compare functions as the depth registers number them.
const EQUAL: u32 = 2;
const LESS_EQUAL: u32 = 3;
const GREATER_EQUAL: u32 = 6;
const ALWAYS: u32 = 7;

type Stencil = Option<(vk::StencilOpState, vk::StencilOpState)>;

struct Wanted {
    hashes: Vec<u64>,
    flags: Vec<String>,
}

fn wanted() -> Option<&'static Wanted> {
    static WANTED: OnceLock<Option<Wanted>> = OnceLock::new();
    WANTED
        .get_or_init(|| {
            let text = std::env::var(DRAW_OVERRIDE_ENV).ok()?;
            let (hashes, flags) = text.split_once(':')?;
            // `*` (or no hash) lists every draw.
            let hashes = hashes.split(',').filter(|it| *it != "*");
            let hashes = hashes.filter_map(|it| u64::from_str_radix(it.trim(), 16).ok());
            Some(Wanted {
                hashes: hashes.collect(),
                flags: flags.split('+').map(str::to_owned).collect(),
            })
        })
        .as_ref()
}

/// The draw's state with the listed changes, when one of its programs is listed.
pub(crate) fn overridden(
    (vertex, pixel): (u64, u64),
    (mut raster, mut depth, mut stencil): (Raster, DepthTest, Stencil),
) -> (Raster, DepthTest, Stencil) {
    let Some(wanted) = wanted() else {
        return (raster, depth, stencil);
    };
    let every = wanted.hashes.is_empty();
    if !every && !wanted.hashes.iter().any(|it| *it == vertex || *it == pixel) {
        return (raster, depth, stencil);
    }
    let before = (depth.compare, depth.write, stencil.is_some());
    for flag in &wanted.flags {
        match flag.as_str() {
            "nocull" => (raster.cull_front, raster.cull_back) = (false, false),
            "nostencil" => {
                stencil = None;
                depth.stencil = false;
            }
            "depthalways" => depth.compare = ALWAYS,
            "equal_lequal" if depth.compare == EQUAL => depth.compare = LESS_EQUAL,
            "equal_gequal" if depth.compare == EQUAL => depth.compare = GREATER_EQUAL,
            "nodepthwrite" => depth.write = false,
            "flip" => raster.front_clockwise = !raster.front_clockwise,
            _ => {}
        }
    }
    static SEEN: OnceLock<Mutex<HashSet<(u64, u64)>>> = OnceLock::new();
    let seen = SEEN.get_or_init(|| Mutex::new(HashSet::new()));
    let first = seen.lock().is_ok_and(|mut it| it.insert((vertex, pixel)));
    if first {
        let flags = &wanted.flags;
        eprintln!("diag override {vertex:016x}/{pixel:016x} was {before:?}: {flags:?}");
    }
    (raster, depth, stencil)
}
