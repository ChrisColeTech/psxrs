use super::super::kinds::POINTS;
use super::super::totals::{Amount, Reads};
use super::*;
use crate::constants::opcodes::*;
use crate::constants::{MEASURED_PLACES, MEASURED_WRITES};

const AT: u64 = 0x1000;
const LENGTH: u64 = 0x100;

fn texture_read(address: u64, length: u64) {
    read(Kind::Textures, address, length, || ());
}

/// The texture reads of a submit that reads one place, does `between`, and reads it again.
fn around(between: impl FnOnce()) -> Reads {
    let submit = submit();
    texture_read(AT, LENGTH);
    between();
    texture_read(AT, LENGTH);
    drop(submit);
    taken().reads[Kind::Textures as usize]
}

/// How many repeats count in the two figures, and the points that were between.
fn counted(reads: &Reads) -> (u64, u64, Vec<&'static str>) {
    assert_eq!(reads.again, Amount(1, LENGTH));
    let between = POINTS.iter().zip(reads.between);
    let between = between.filter(|(_, it)| *it == Amount(1, LENGTH));
    (
        reads.no_write.0,
        reads.no_overlap.0,
        between.map(|(name, _)| *name).collect(),
    )
}

/// Each kind of packet and write is told apart. Waits and fences end both figures, any write
/// ends the first, and only one that overlaps ends the second.
#[test]
fn each_point_between_two_reads_is_counted() {
    let _alone = alone();
    let nothing = around(|| ());
    assert_eq!(counted(&nothing), (1, 1, vec![]));
    assert_eq!((nothing.places, nothing.repeated), (1, 1));
    let run = |opcode: u8, body: &[u32], target: Option<u64>| {
        let reads = around(|| {
            packets::timed(opcode, body, || {
                if let Some(target) = target {
                    write(target, 4);
                }
            });
        });
        counted(&reads)
    };
    let (inside, after) = (Some(AT + LENGTH - 1), Some(AT + LENGTH));
    let dump = INCREMENT_DRAW_COUNTER;
    assert_eq!(run(DMA_DATA, &[], None), (1, 1, vec![]), "to registers");
    assert_eq!(run(DMA_DATA, &[], after), (0, 1, vec!["DMA writes"]));
    assert_eq!(run(DMA_DATA, &[], inside), (0, 0, vec!["DMA writes"]));
    assert_eq!(run(DMA_DATA, &[], Some(AT - 4)).1, 1, "just before");
    assert_eq!(run(WRITE_DATA, &[], inside), (0, 0, vec!["data writes"]));
    assert_eq!(run(dump, &[], inside), (0, 0, vec!["dumps"]));
    assert_eq!(run(dump, &[], after), (0, 1, vec!["dumps"]));
    let wait = run(WAIT_REGISTER_OR_MEMORY, &[], None);
    assert_eq!(wait, (0, 0, vec!["waits"]));
    let (pipe, shader) = (EVENT_WRITE_END_OF_PIPE, EVENT_WRITE_END_OF_SHADER);
    let label = run(shader, &[], after);
    assert_eq!(label, (0, 0, vec!["fences", "labels"]));
    let interrupt = run(pipe, &[0, 0, 1 << 24, 0, 0], None);
    assert_eq!(interrupt, (0, 0, vec!["fences", "interrupts"]));
    let quiet = run(pipe, &[0, 0, 0, 0, 0], None);
    assert_eq!(quiet, (0, 0, vec!["fences"]));
    for (opcode, name) in [
        (ACQUIRE_MEMORY, "acquires"),
        (EVENT_WRITE, "events"),
        (PFP_SYNC_ME, "syncs"),
    ] {
        assert_eq!(run(opcode, &[], None), (1, 1, vec![name]));
    }
    let buffer = around(|| spent(Span::Packets, || ()));
    assert_eq!(counted(&buffer), (1, 1, vec!["buffer starts"]));
    let other = around(|| write(AT, 1));
    assert_eq!(counted(&other), (0, 0, vec!["other writes"]));
}

/// A place is its exact range and kind. Another range that overlaps it is counted apart.
#[test]
fn places_are_exact_ranges() {
    let _alone = alone();
    let open = submit();
    texture_read(AT, LENGTH);
    texture_read(AT, LENGTH / 2);
    texture_read(AT + LENGTH, LENGTH);
    read(Kind::Buffers, AT, LENGTH, || ());
    for _ in 0..2 {
        texture_read(AT, LENGTH);
    }
    drop(open);
    let reads = taken().reads;
    let textures = reads[Kind::Textures as usize];
    assert_eq!((textures.places, textures.repeated), (3, 1));
    assert_eq!(textures.all.0, 5);
    assert_eq!(textures.again, Amount(2, 2 * LENGTH));
    assert_eq!(textures.overlapping, Amount(1, LENGTH / 2));
    assert_eq!(reads[Kind::Buffers as usize].again, Amount(0, 0));
}

/// A submit's start ends every repeat. The places of the submit before it are counted apart,
/// and so is a flip between the two.
#[test]
fn a_new_submit_starts_again() {
    let _alone = alone();
    let mut before = Vec::new();
    for flips in [false, false, true] {
        if flips {
            flip();
        }
        let reads = around(|| ());
        assert_eq!(reads.again, Amount(1, LENGTH));
        before.push((reads.before.0, reads.before_flip.0));
    }
    assert_eq!(before, [(0, 0), (1, 0), (1, 1)]);
}

/// Compares are counted with their bytes: a first use apart from one whose texture the submit
/// before also used, and from later uses. Only the submit just before counts.
#[test]
fn texture_uses_are_counted_by_the_submit_before() {
    use crate::model::tiling::{Surface, TileMode};
    let _alone = alone();
    let surface = Surface {
        mode: TileMode::from_index(8).expect("linear"),
        element_bytes: 4,
        block: 1,
        width: 8,
        height: 8,
        pitch: 16,
        depth: 1,
        layers: 1,
        levels: 1,
        padded: false,
    };
    let use_texture = |address: u64, bytes: usize, compared: Compared| {
        let key = TextureKey {
            address,
            swizzle: 0,
            surface,
            volume: false,
            line: false,
            format: ash::vk::Format::R8G8B8A8_UNORM,
            biased: None,
        };
        texture(&key, bytes, || compared);
    };
    let open = submit();
    use_texture(1, 10, Compared::NotKept);
    use_texture(1, 10, Compared::Changed);
    use_texture(2, 200, Compared::Same);
    drop(open);
    let open = submit();
    use_texture(1, 10, Compared::Same);
    use_texture(2, 200, Compared::Changed);
    use_texture(3, 3000, Compared::Same);
    use_texture(3, 3000, Compared::Same);
    drop(open);
    // Texture 1 was last used two submits ago.
    drop(submit());
    let open = submit();
    use_texture(1, 10, Compared::Same);
    drop(open);
    let none = Amount(0, 0);
    let first = [Amount(3, 3210), none, Amount(1, 10)];
    let next = [Amount(1, 10), Amount(1, 200), none];
    let again = [Amount(1, 3000), Amount(1, 10), none];
    assert_eq!(taken().textures, [first, next, again]);
}

/// Past its limits, tracking says what it dropped, and a dropped write may be anywhere.
#[test]
fn what_is_dropped_is_counted() {
    let _alone = alone();
    let open = submit();
    texture_read(AT, LENGTH);
    (0..=MEASURED_WRITES).for_each(|_| write(0, 1));
    texture_read(AT, LENGTH);
    (1..=MEASURED_PLACES as u64).for_each(|it| read(Kind::Indices, it, 1, || ()));
    (0..=crate::constants::MEASURED_PROGRAMS as u64).for_each(pixel_program);
    drop(open);
    let totals = taken();
    assert_eq!(totals.dropped, [1, 1, 1]);
    assert_eq!(totals.reads[0].again.0, 1);
    assert_eq!(totals.reads[0].no_overlap.0, 0);
    let lines = totals.lines();
    assert!(lines.contains(&"dropped: 1 places or textures, 1 writes, 1 programs".to_owned()));
}
