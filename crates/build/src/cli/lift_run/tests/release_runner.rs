//! CPU-only probe. A generated runner is paused at an import. Exercise the real channel,
//! protection records, watch and mirror while substituting only renderer completion.

use gpu::{Draw, Error, Executor, Flush, Registers, Renderer};
use os::{GuestAccess, GuestMapper};

use super::channel::{Channel, Event};
use super::guest_access::{Access, release::Releases};
use crate::constants::guest::MAP_PAGE;
use crate::services::platform::TrackBlock;

struct Device<'a> {
    finish: Box<dyn FnMut() + 'a>,
    writes: Vec<Option<(u64, u64)>>,
}

impl Renderer for Device<'_> {
    fn draw(&mut self, _: &Registers, _: &Draw, _: &dyn GuestAccess) -> Result<(), Error> {
        unreachable!()
    }
    fn finish(&mut self, why: Flush) -> Result<(), Error> {
        if why == Flush::EndOfShader {
            (self.finish)();
        }
        Ok(())
    }
    fn guest_wrote(&mut self, range: Option<(u64, u64)>) {
        self.writes.push(range);
    }
}

pub(crate) fn check(
    child: &mut std::process::Child,
    output: impl std::io::Read + Send + 'static,
    block: TrackBlock,
    at: u64,
    request: u64,
) {
    let (events, observed) = std::sync::mpsc::channel();
    let channel = Channel::over(child.stdin.take().expect("runner input"), output, events);
    let mut access = Access::open(channel, child, 0..0, Some(block)).expect("open lift memory");
    access.releases = None;
    access.map(at, MAP_PAGE, 3).expect("map");
    access.write(at, &[7; 8]).expect("sentinels");
    assert_eq!(access.release_snapshot(at), "eligible");
    assert!(access.release_word(at).unwrap().is_none());
    access.releases = Some(Releases::default());
    let inspect = || {
        access
            .channel
            .transact(1, &format!("READ {at:x} 8"))
            .expect("runner read")
    };
    let packet = [
        0xc005_4902,
        0x62f,
        0x2300_0000,
        at as u32,
        (at >> 32) as u32,
        99,
        0,
    ];
    let before = access.watch(at, 4, None).stamp.expect("watch stamp");
    assert_eq!(access.release_snapshot(at), "eligible");
    assert!(access.watch(at, 4, Some(before)).unchanged);
    let limit = std::time::Duration::from_secs(5);
    let mut device = Device {
        finish: Box::new(|| {
            access
                .channel
                .respond(request, "RETURN I 0")
                .expect("start polling");
            let start = std::time::Instant::now();
            let mut marker = [0; 4];
            while marker == [0; 4] {
                access.read(at + 4096, &mut marker).expect("polling marker");
                assert!(start.elapsed() < limit, "guest did not start polling");
                std::thread::yield_now();
            }
            assert_eq!(marker, [7; 4]);
            assert!(
                observed.try_recv().is_err(),
                "guest escaped before completion"
            );
        }),
        writes: Vec::new(),
    };
    Executor::new()
        .expect("executor")
        .run(&packet, &access, &mut device)
        .expect("checked publication");
    let next = observed.recv_timeout(limit);
    assert!(matches!(next, Ok(Event::Request(line)) if line.contains(" CALL 0 400020 ")));
    assert_eq!(inspect(), "6300000007070707");
    assert_eq!(device.writes, [Some((at, 4))]);
    assert!(!access.watch(at, 4, Some(before)).unchanged);
    for unmap in [false, true] {
        device.writes.clear();
        let memory = &access;
        device.finish = Box::new(move || {
            std::thread::scope(|s| {
                s.spawn(|| {
                    if unmap {
                        memory.unmap(at, MAP_PAGE).expect("AMM unmap");
                        assert_eq!(memory.release_snapshot(at), "absent");
                        memory.map(at, MAP_PAGE, 3).expect("remap");
                    } else {
                        memory.protect(at, MAP_PAGE, 1).expect("revoke");
                        assert_eq!(memory.release_snapshot(at), "readonly");
                        assert!(memory.release_word(at).is_err());
                        memory.protect(at, MAP_PAGE, 3).expect("restore");
                    }
                });
            });
        });
        access.write(at, &[7; 8]).expect("reset sentinels");
        let error = Executor::new()
            .expect("executor")
            .run(&packet, &access, &mut device)
            .expect_err("ticket was revoked");
        assert!(error.to_string().contains("revoked"), "{error}");
        assert!(device.writes.is_empty());
        assert_eq!(
            inspect(),
            if unmap {
                "0000000000000000"
            } else {
                "0707070707070707"
            }
        );
        device.finish = Box::new(|| {});
    }
}
