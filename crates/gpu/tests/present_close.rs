//! CPU-only AGC packet/HLE boundary: a cancelled flip is not a fault or accepted frame.
use gpu::{Error, Gfx10Queue, Host, HostSource};
use os::{AgcDisplay, AgcQueue, CommandBuffer, GuestAccess, RegistryError};
use std::sync::Arc;

struct Display {
    code: Option<i32>,
}
impl AgcDisplay for Display {
    fn buffers(&self) -> Result<Vec<(usize, u64)>, RegistryError> {
        Ok(Vec::new())
    }
    fn wait_safe(&self, _: u32, _: u32) -> Result<(), RegistryError> {
        Ok(())
    }
    fn flip(&self, _: u32, _: u32, _: u32, _: i64) -> Result<(), RegistryError> {
        let error = match self.code {
            Some(code) => Error::Vulkan {
                operation: "surface capability query",
                code,
            },
            None => Error::LifecycleStop("requested window close".into()),
        };
        Err(error.into_registry("present"))
    }
}

struct Memory;
impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        assert_eq!(address, 0x1000);
        let flip: [u32; 6] = [0xc004_105c, 1, 0, 1, 7, 0];
        let words: Vec<u8> = flip.iter().flat_map(|word| word.to_le_bytes()).collect();
        bytes.copy_from_slice(&words);
        Ok(())
    }
    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Err(RegistryError::new(
            "test",
            "memory",
            "write after cancelled flip",
        ))
    }
}

#[test]
fn agc_packet_preserves_close_cancellation_and_real_vulkan_faults() {
    for code in [None, Some(-1000000000), Some(-4)] {
        let queue = Gfx10Queue::new();
        let error = queue
            .submit(
                CommandBuffer {
                    address: 0x1000,
                    bytes: 24,
                },
                &Display { code },
                &Memory,
            )
            .unwrap_err();
        assert_eq!(
            error.kind,
            if code.is_none() {
                os::LIFECYCLE_STOP
            } else {
                "gpu"
            }
        );
        if let Some(code) = code {
            assert!(error.detail.contains("surface capability query"), "{error}");
            assert!(error.detail.contains(&code.to_string()), "{error}");
        }
        assert_eq!(queue.counts().flips, 0);
        assert_eq!(queue.counts().finished, 0);
    }
}

struct Closed;
impl HostSource for Closed {
    fn host(&self) -> Result<&Host, RegistryError> {
        Err(
            Error::LifecycleStop("requested close before lazy device".into())
                .into_registry("device"),
        )
    }
}

#[test]
fn agc_late_submit_preserves_lazy_device_cancellation_before_memory_or_device_work() {
    let queue = Gfx10Queue::drawing(Arc::new(Closed));
    let error = queue
        .submit(
            CommandBuffer {
                address: 0,
                bytes: 0,
            },
            &Display { code: None },
            &Memory,
        )
        .unwrap_err();
    assert_eq!(error.kind, os::LIFECYCLE_STOP);
    assert_eq!(queue.counts().flips, 0);
    assert_eq!(queue.counts().draws, 0);
}
