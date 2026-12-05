#![allow(clippy::expect_used)]

//! AMM through its engine: the window it reports, direct memory given for automatic use, PRT
//! records submitted from the command memory and run in order (the map before the counter
//! write that an APR wait then sees), and the checks of the records and the submission.

#[allow(dead_code)]
#[path = "support/ampr_title.rs"]
mod ampr_title;

const AMPR: &str = "libSceAmpr";
const KERNEL: &str = "libkernel";
const RANGES: &str = "wkQR9+xTFKY";
const GIVE: &str = "Q07J7XpvhrU";
const CONSTRUCT: &str = "8aI7R7WaOlc";
const AMM_CONSTRUCT: &str = "EDq5bqCqYpA";
const SET_BUFFER: &str = "N-FSPA4S3nI";
const OFFSET: &str = "GnxKOHEawhk";
const MAP_AS_PRT: &str = "ZJCgt+aPHAU";
const ALLOCATE_PA: &str = "d3lKWPM6odc";
const UNMAP_TO_PRT: &str = "3A2X6OCHtnA";
const WRITE_COUNTER: &str = "jK+yuYCI7MA";
const WAIT_COUNTER: &str = "cQb8Zr8Q0Y0";
const AMM_SUBMIT: &str = "lwS-7y3jcBI";
const SUBMIT_RESULT: &str = "ASoW5WE-UPo";
const WAIT: &str = "rqwFKI4PAiM";
const INVALID: u64 = 0x8002_0016;
const FAULT: u64 = 0x8002_000e;
const OUTPUTS: [u64; 4] = [0x1100, 0x1108, 0x1110, 0x1118];
const GIVEN: u64 = 0x1120;
const OBJECTS: [u64; 2] = [0x1200, 0x1240];
const BUFFERS: [u64; 2] = [0x2000, 0x2400];
const RESULT: u64 = 0x3200;
const ID: u64 = 0x3220;
const WINDOW: u64 = 0x800_0000_0000;
const PAGE: u64 = 0x4000;

fn u64_at(title: &ampr_title::Title, at: u64) -> u64 {
    u64::from_le_bytes(title.get(at))
}

#[test]
fn the_window_and_direct_memory_for_automatic_maps() {
    let title = ampr_title::title("amm-window");
    assert_eq!(title.call(AMPR, RANGES, &OUTPUTS), 0);
    let end = WINDOW + (512 << 30);
    let read = OUTPUTS.map(|at| u64_at(&title, at));
    assert_eq!(read, [WINDOW, end, end, end]);
    assert_eq!(title.call(AMPR, RANGES, &[OUTPUTS[0], 0, 1, 2]), FAULT);
    let give = |size, alignment, usage| {
        let args = [0, 1 << 40, size, alignment, usage, GIVEN];
        title.call(AMPR, GIVE, &args)
    };
    assert_eq!(give(4 << 20, 0, 1), 0);
    assert_eq!(u64_at(&title, GIVEN) % (2 << 20), 0);
    assert_eq!(give(4 << 20, 0, 0), 0, "direct usage");
    assert_eq!(give(0x10_0000, 0, 1), INVALID, "not whole 2 MiB blocks");
    assert_eq!(give(2 << 20, 0, 2), INVALID, "no such usage");
    assert_eq!(give(1 << 40, 0, 1), 0x8002_0023, "more than there is");
}

#[test]
fn prt_records_run_on_the_amm_engine_in_order() {
    let (title, mapped) = ampr_title::title_mapped("amm-prt");
    let args = [0, 1 << 40, 2 << 20, 0, 1, GIVEN];
    assert_eq!(title.call(AMPR, GIVE, &args), 0);
    for (object, buffer) in OBJECTS.iter().zip(BUFFERS) {
        assert_eq!(title.call(AMPR, CONSTRUCT, &[*object]), 0);
        assert_eq!(title.call(AMPR, AMM_CONSTRUCT, &[*object]), 0);
        assert_eq!(title.call(AMPR, SET_BUFFER, &[*object, buffer, 0x40]), 0);
    }
    let (amm, apr) = (OBJECTS[0], OBJECTS[1]);
    let range = |pages: u64| [amm, WINDOW, pages * PAGE];
    assert_eq!(title.call(AMPR, MAP_AS_PRT, &range(4)), 0);
    let [_, at, size] = range(2);
    assert_eq!(title.call(AMPR, ALLOCATE_PA, &[amm, at, size, 0, 0x33]), 0);
    assert_eq!(title.call(AMPR, WRITE_COUNTER, &[amm, 5, 1, 7, 0, 0]), 0);
    // 12 + 16 + 4 bytes; the submission names the command memory
    assert_eq!(title.call(AMPR, OFFSET, &[amm]), 0x20);
    assert_eq!(
        title.call(AMPR, AMM_SUBMIT, &[BUFFERS[0], 0x21, 0]),
        INVALID
    );
    assert_eq!(
        title.call(AMPR, AMM_SUBMIT, &[BUFFERS[0], 0x20, 3]),
        INVALID
    );
    assert_eq!(title.call(AMPR, AMM_SUBMIT, &[BUFFERS[0], 0x20, 2]), 0);
    // an APR buffer that waits for the counter, then by id
    assert_eq!(title.call(AMPR, WAIT_COUNTER, &[apr, 5, 1, 7, 0, 0]), 0);
    assert_eq!(title.call(KERNEL, SUBMIT_RESULT, &[apr, 0, RESULT, ID]), 0);
    let id = u32::from_le_bytes(title.get(ID));
    assert_eq!(title.call(KERNEL, WAIT, &[u64::from(id)]), 0);
    let calls = mapped.0.lock().expect("mapped").clone();
    assert_eq!(calls, [("map", WINDOW, 2 * PAGE, 0x33)]);
}

#[test]
fn bad_amm_records_are_refused() {
    let title = ampr_title::title("amm-refused");
    let object = OBJECTS[0];
    assert_eq!(title.call(AMPR, AMM_CONSTRUCT, &[0]), INVALID);
    assert_eq!(title.call(AMPR, CONSTRUCT, &[object]), 0);
    assert_eq!(
        title.call(AMPR, UNMAP_TO_PRT, &[object, WINDOW, PAGE]),
        0x8002_0001
    );
    assert_eq!(title.call(AMPR, SET_BUFFER, &[object, BUFFERS[0], 0x18]), 0);
    assert_eq!(
        title.call(AMPR, MAP_AS_PRT, &[object, WINDOW + 1, PAGE]),
        INVALID
    );
    assert_eq!(
        title.call(AMPR, UNMAP_TO_PRT, &[object, PAGE, PAGE]),
        INVALID
    );
    let execute = [object, WINDOW, PAGE, 0, 0x4];
    assert_eq!(title.call(AMPR, ALLOCATE_PA, &execute), INVALID);
    assert_eq!(title.call(AMPR, MAP_AS_PRT, &[object, WINDOW, PAGE]), 0);
    // 0x18 bytes: 12 used, a 16-byte record does not fit
    let allocate = [object, WINDOW, PAGE, 0, 0x3];
    assert_eq!(title.call(AMPR, ALLOCATE_PA, &allocate), 0x8002_0010);
}
