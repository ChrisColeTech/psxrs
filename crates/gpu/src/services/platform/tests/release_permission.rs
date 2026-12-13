//! A writable section is not authority to write the guest's view. Exercise the same
//! ReleaseMem twice with unchanged section identity and different guest protection.

use super::owned_words::OwnedWords;
use crate::constants::opcodes::RELEASE_MEMORY;
use crate::services::executor::QueuedWrite;
use crate::{Draw, Error, Executor, Flush, Registers, Renderer};
use os::sections::{GuestSection, GuestSections};
use os::{GuestAccess, Protections, RegistryError};
use std::sync::atomic::Ordering;

const AT: u64 = 0x1_0000_0000;
const SIZE: u64 = 65536;

struct View {
    words: OwnedWords,
    permissions: Protections,
}

impl GuestSections for View {
    fn generation(&self) -> u64 {
        1
    }

    fn live(&self) -> Vec<GuestSection> {
        vec![GuestSection {
            address: AT,
            size: SIZE,
            offset: 0,
            serial: 1,
        }]
    }

    fn open(&self, section: &GuestSection) -> Result<u64, String> {
        assert_eq!(*section, self.live()[0]);
        self.words.open()
    }
}

impl GuestAccess for View {
    fn read(&self, at: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        assert_eq!(at, AT);
        bytes.copy_from_slice(&self.words.words()[0].load(Ordering::Acquire).to_le_bytes());
        Ok(())
    }

    fn write(&self, at: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        assert_eq!(at, AT);
        let protection = self.permissions.reported(at)?.unwrap_or_default();
        if Protections::access(protection) & Protections::WRITE == 0 {
            return Err(RegistryError::new("test", "write", "guest read-only"));
        }
        let word = bytes
            .try_into()
            .map_err(|_| RegistryError::new("test", "write", "not a word"))?;
        let value = u32::from_le_bytes(word);
        self.words.words()[0].store(value, Ordering::Release);
        Ok(())
    }

    fn sections(&self) -> Option<&dyn GuestSections> {
        Some(self)
    }
}

#[derive(Default)]
struct Device(Vec<Option<(u64, u64)>>);

impl Renderer for Device {
    fn draw(&mut self, _: &Registers, _: &Draw, _: &dyn GuestAccess) -> Result<(), Error> {
        unreachable!()
    }

    fn finish(&mut self, _: Flush) -> Result<(), Error> {
        Ok(())
    }

    fn after_dispatches(&mut self, _: QueuedWrite) -> Result<bool, Error> {
        Err(Error::Driver(
            "no permission proof for a device write".into(),
        ))
    }

    fn guest_wrote(&mut self, range: Option<(u64, u64)>) {
        self.0.push(range);
    }
}

#[test]
fn a_live_readable_word_with_stable_generation_can_refuse_release_mem() {
    let view = View {
        words: OwnedWords::new(SIZE, 7).unwrap(),
        permissions: Protections::default(),
    };
    let mut executor = Executor::new().unwrap();
    let mut device = Device::default();
    let header = 0xc005_0002 | u32::from(RELEASE_MEMORY) << 8;
    let packet = [header, 0x62f, 0x2300_0000, 0, 1, 99, 0];
    view.permissions.set(AT, SIZE, Protections::READ).unwrap();
    let sections = view.sections().unwrap();
    let before = (sections.generation(), sections.live());
    let mut read = [0; 4];
    view.read(AT, &mut read).unwrap();
    assert_eq!(u32::from_le_bytes(read), 7);
    let error = executor.run(&packet, &view, &mut device).unwrap_err();
    assert!(error.to_string().contains("guest read-only"), "{error}");
    assert!(device.0.is_empty());
    view.permissions.set(AT, SIZE, Protections::WRITE).unwrap();
    assert_eq!(before, (sections.generation(), sections.live()));
    view.read(AT, &mut read).unwrap();
    assert_eq!(u32::from_le_bytes(read), 7);
    executor.run(&packet, &view, &mut device).unwrap();
    assert_eq!(device.0, [Some((AT, 4))]);
    assert!(executor.take_events().is_empty());
    assert_eq!(view.words.words()[0].load(Ordering::Acquire), 99);
    assert_eq!(view.words.words()[1].load(Ordering::Acquire), 7);
}
