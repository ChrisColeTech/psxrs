use super::*;
use crate::cli::lift_run::{frames_ahead::Frames, graphics};
use crate::lift::title_hooks::{FIRST_LIGHT, FRAMES_AHEAD};
use os::{GuestAccess, RegistryError};
use std::sync::mpsc;
use std::time::Duration;

const BASE: u64 = 0x1_4000_0000;
const LABEL: u64 = 0x40_0000;
const LIMIT: Duration = Duration::from_secs(5);

struct Memory(mpsc::Sender<()>);

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        if let Some(site) = FRAMES_AHEAD
            .sites
            .iter()
            .find(|s| BASE + s.offset == address)
        {
            bytes.copy_from_slice(site.original);
        } else if address == BASE + FIRST_LIGHT.labels {
            bytes.copy_from_slice(&LABEL.to_le_bytes());
        } else if address == BASE + FIRST_LIGHT.particle_manager + 0x1b88 {
            bytes.copy_from_slice(&5u32.to_le_bytes());
        } else if address == BASE + FIRST_LIGHT.particle_manager + 0x1b8c {
            bytes.fill(0);
        } else {
            assert_eq!(address, LABEL);
            bytes.fill(0);
            self.0.send(()).unwrap();
        }
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        panic!("cancellation must not write the label");
    }
}

#[test]
fn close_releases_a_polling_particle_join_without_guest_continuation() {
    let registry = Arc::new(os::Registry::default());
    let graphics = graphics::create(None);
    graphics.stop_registry_on_close(&registry);
    let (read, reads) = mpsc::channel();
    let guest = Guest {
        memory: Arc::new(Memory(read)),
        call: Box::new(|_, _| unreachable!()),
        settle: Box::new(|| unreachable!()),
        stopped: cancellation(&registry),
    };
    let frames = Frames::new(guest, BASE, &FIRST_LIGHT);
    let join = FRAMES_AHEAD
        .sites
        .iter()
        .position(|site| site.name == "particle-join")
        .unwrap() as u32;
    let hook = cancellable(
        registry,
        Some(Arc::new(move |id, gpr| frames.hook(id, gpr))),
    );
    let mut gpr = [0; 16];
    gpr[3] = BASE + FIRST_LIGHT.particle_manager;
    // First join records target 5. The second one polls the permanent zero.
    assert_eq!(hook(join, &mut gpr), Some(true));
    reads.recv_timeout(LIMIT).unwrap();
    let (done, result) = mpsc::channel();
    let worker = std::thread::spawn(move || done.send(hook(join, &mut gpr)).unwrap());
    reads.recv_timeout(LIMIT).unwrap();
    reads.recv_timeout(LIMIT).unwrap();
    assert!(matches!(result.try_recv(), Err(mpsc::TryRecvError::Empty)));
    graphics.close_window().unwrap();
    assert_eq!(result.recv_timeout(LIMIT).unwrap(), None);
    worker.join().unwrap();
}

#[test]
fn cancellation_overrides_both_answers_and_skips_later_hook_work() {
    for resume in [false, true] {
        let registry = Arc::new(os::Registry::default());
        let stop = registry.clone();
        let hook = cancellable(
            registry,
            Some(Arc::new(move |_, _| {
                assert!(!stop.lifecycle_stopped());
                stop.stop_lifecycle();
                resume
            })),
        );
        assert_eq!(hook(0, &mut [0; 16]), None);
        assert_eq!(hook(0, &mut [0; 16]), None);
    }
    let registry = Arc::new(os::Registry::default());
    let off = cancellable(registry.clone(), None);
    assert_eq!(off(0, &mut [0; 16]), Some(false));
    registry.stop_lifecycle();
    assert_eq!(off(0, &mut [0; 16]), None);
}
