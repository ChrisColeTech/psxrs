use std::time::Duration;

use super::{Gfx10Times, Part, Spent, Totals, part};
use crate::model::gfx10::Command;

/// Each part keeps its own count and time, and they are taken once.
#[test]
fn parts_are_counted_apart_and_taken_once() {
    let totals = Totals::new();
    let ms = Duration::from_millis;
    totals.add(Part::Buffers, ms(30), 0);
    totals.add(Part::Draws, ms(4), 0);
    totals.add(Part::Draws, ms(6), 0);
    totals.add(Part::Compiles, ms(2), 0);
    totals.add(Part::Flips, ms(1), 0);
    totals.add(Part::TextureReads, ms(3), 4096);
    totals.add(Part::TextureReads, ms(5), 1024);
    let spent = |count, time, bytes| Spent { count, time, bytes };
    let expected = Gfx10Times {
        buffers: spent(1, ms(30), 0),
        draws: spent(2, ms(10), 0),
        compiles: spent(1, ms(2), 0),
        flips: spent(1, ms(1), 0),
        texture_reads: spent(2, ms(8), 5120),
        ..Gfx10Times::default()
    };
    assert_eq!(totals.take(), expected);
    assert_eq!(totals.take(), Gfx10Times::default());
}

/// Only draws, waits, safe-buffer waits and flips are counted alone.
#[test]
fn a_command_is_counted_in_its_own_part() {
    let wait = Command::Wait {
        address: 0x1000,
        function: 3,
        reference: 1,
        mask: !0,
        wide: false,
    };
    let safe = Command::WaitSafe { port: 0, buffer: 1 };
    let flip = Command::Flip {
        port: 0,
        buffer: 1,
        mode: 1,
        argument: 0,
    };
    let release = Command::Release {
        address: 0x1000,
        value: 1,
        bytes: 4,
        clock: false,
    };
    assert!(matches!(part(&wait), Some(Part::Waits)));
    assert!(matches!(part(&safe), Some(Part::SafeWaits)));
    assert!(matches!(part(&flip), Some(Part::Flips)));
    assert!(part(&release).is_none());
    assert!(part(&Command::Nothing).is_none());
    assert!(part(&Command::Instances(2)).is_none());
}
