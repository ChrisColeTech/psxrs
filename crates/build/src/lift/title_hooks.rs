//! A title's patch table: host hooks at guest instructions (`translator::Hook`), keyed by the
//! title and checked against the original bytes at each site when the title is lifted. A patch
//! whose bytes differ anywhere is refused by name and none of its hooks is emitted, so its title
//! runs its own code. Each patch has a setting per platform, read when the title runs.
//!
//! First Light's frames ahead (docs/waves/ISSREF.md item 3): the sites of the reference's
//! `port/native/tables/hooks.txt` (`hook_frames_wait`, `hook_frames_rotate`, `hook_frames_free`,
//! `hook_frames_particles`, `hook_particle_join`), found in CUSA00575 1.01 by the same bytes.

#[path = "title_hooks/table.rs"]
mod table;

use std::collections::BTreeMap;

pub use table::{FIRST_LIGHT, FRAMES_AHEAD, FramesAddresses};
use translator::{DecodedFunction, Hook};

/// One hooked instruction: its name, its offset in the main module, the bytes that must be there,
/// and the offset the guest continues at when the hook answers so.
pub struct Site {
    pub name: &'static str,
    pub offset: u64,
    pub original: &'static [u8],
    pub resume: Option<u64>,
}

/// Whether a patch is on, by default, when its title runs on each platform.
#[derive(Clone, Copy)]
pub struct Platforms {
    pub macos: bool,
    pub windows: bool,
}

pub struct Patch {
    pub title: &'static str,
    pub name: &'static str,
    pub sites: &'static [Site],
    pub platforms: Platforms,
}

/// Every patch; a hook's id is its patch's place here times `PER_PATCH`, plus its site's.
pub const PATCHES: [&Patch; 1] = [&FRAMES_AHEAD];
pub const PER_PATCH: u32 = 16;

/// The hook id's patch and site.
pub fn site_of(id: u32) -> Option<(&'static Patch, &'static Site)> {
    let patch = PATCHES.get((id / PER_PATCH) as usize)?;
    Some((patch, patch.sites.get((id % PER_PATCH) as usize)?))
}

/// The hooks `title`'s main module (at `base`) gets: each of its patches whose every site has
/// its original bytes, with its resume in the same function. A refused patch is named.
pub fn hooks(title: &str, base: u64, functions: &[DecodedFunction]) -> BTreeMap<u64, Hook> {
    let mut hooks = BTreeMap::new();
    for (place, patch) in PATCHES.iter().enumerate() {
        if patch.title != title {
            continue;
        }
        match checked(patch, base, functions) {
            Ok(()) => {
                for (index, site) in patch.sites.iter().enumerate() {
                    let id = place as u32 * PER_PATCH + index as u32;
                    let resume = site.resume.map(|resume| base + resume);
                    hooks.insert(base + site.offset, Hook { id, resume });
                }
                let Platforms { macos, windows } = patch.platforms;
                println!(
                    "lift: {} for {title}: {} hooks (on by default: macOS {macos}, Windows \
                     {windows})",
                    patch.name,
                    patch.sites.len()
                );
            }
            Err(why) => println!("lift: {} for {title} refused: {why}", patch.name),
        }
    }
    hooks
}

/// Whether every site of `patch` has its bytes, in a lifted function that also holds its resume.
pub fn checked(patch: &Patch, base: u64, functions: &[DecodedFunction]) -> Result<(), String> {
    for site in patch.sites {
        let at = base + site.offset;
        let named = |what: &str| format!("{} at {at:#x}: {what}", site.name);
        let function = functions
            .iter()
            .find(|function| function.start <= at && at < function.end)
            .ok_or_else(|| named("no lifted function holds it"))?;
        let from = (at - function.image_base) as usize;
        let found = function.image.get(from..from + site.original.len());
        if found != Some(site.original) {
            return Err(named("its bytes differ from the table's"));
        }
        if let Some(resume) = site.resume.map(|resume| base + resume)
            && !(function.start <= resume && resume < function.end)
        {
            return Err(named("its resume is in another function"));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests/title_hooks.rs"]
mod tests;
