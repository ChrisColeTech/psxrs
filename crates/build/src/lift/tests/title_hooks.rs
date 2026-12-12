use std::sync::Arc;

use translator::DecodedFunction;

use super::{FRAMES_AHEAD, PER_PATCH, hooks, site_of};

const BASE: u64 = 0x1_4000_0000;
const SPAN: usize = 0x50_0000;

/// One lifted function over the whole main module, with the table's bytes where `bytes` puts
/// them.
fn module(bytes: impl Fn(&mut [u8])) -> Vec<DecodedFunction> {
    let mut image = vec![0u8; SPAN];
    bytes(&mut image);
    vec![DecodedFunction {
        name: "main".to_owned(),
        start: BASE,
        end: BASE + SPAN as u64,
        bytes: Vec::new(),
        image_base: BASE,
        image: Arc::from(image),
        instructions: Vec::new(),
        tables: None,
    }]
}

fn originals(image: &mut [u8]) {
    for site in FRAMES_AHEAD.sites {
        let at = site.offset as usize;
        image[at..at + site.original.len()].copy_from_slice(site.original);
    }
}

#[test]
fn first_light_s_sites_with_their_bytes_get_every_hook_and_resume() {
    let found = hooks("CUSA00575", BASE, &module(originals));
    assert_eq!(found.len(), FRAMES_AHEAD.sites.len());
    let wait = found[&(BASE + 0x23_9177)];
    assert_eq!(wait.resume, Some(BASE + 0x23_919a));
    assert_eq!(found[&(BASE + 0x1c_5c41)].resume, None);
    for (at, hook) in &found {
        let (_, site) = site_of(hook.id).unwrap();
        assert_eq!(BASE + site.offset, *at);
        assert!(hook.id < PER_PATCH);
    }
}

#[test]
fn one_site_whose_bytes_differ_refuses_the_whole_patch() {
    let changed = module(|image| {
        originals(image);
        image[0x18_de64] ^= 0xff;
    });
    assert!(hooks("CUSA00575", BASE, &changed).is_empty());
}

#[test]
fn another_title_gets_none_whatever_its_bytes() {
    assert!(hooks("CUSA00223", BASE, &module(originals)).is_empty());
}

#[test]
fn a_site_outside_every_lifted_function_refuses_the_patch() {
    let mut functions = module(originals);
    functions[0].end = BASE + 0x20_0000;
    assert!(hooks("CUSA00575", BASE, &functions).is_empty());
}
