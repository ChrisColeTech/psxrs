//! A producer publishes on the first overlapping watch, not at dispatch. Exercise the
//! real looking / binding handoff, separate kept ranges and cached index reach.

use super::{Bound, Pool, bindings, bound, draw_looks};
use crate::model::{Draw, Indices};
use crate::services::platform::HostSpans;
use crate::services::renderer::first_pass::Looking;
use crate::services::renderer::modules::Module;
use crate::services::renderer::request::StreamBytes;
use crate::services::renderer::stages::Stage;
use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};
use shader::{BufferResource, ResourcePlan, ValueId, WordPath};
use std::sync::{Arc, Mutex};

const AT: u64 = 0x4000;

#[derive(Default)]
struct Memory {
    words: [u16; 4],
    pending: Option<u16>,
    layout: u64,
    epoch: u64,
    written: u64,
    reads: usize,
    failed: bool,
}

#[derive(Default)]
struct Producer(Mutex<Memory>);

impl Producer {
    fn dispatch(&self, index: u16) {
        self.0.lock().unwrap().pending = Some(index);
    }
}

impl GuestAccess for Producer {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let mut m = self.0.lock().unwrap();
        assert_eq!((address, bytes.len()), (AT, 8));
        if m.failed {
            return Err(RegistryError::new("mock", "producer", "failed wait"));
        }
        assert!(m.pending.is_none(), "read before the producer was visible");
        m.reads += 1;
        for (out, word) in bytes.as_chunks_mut::<2>().0.iter_mut().zip(m.words) {
            out.copy_from_slice(&word.to_le_bytes());
        }
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("only the delayed producer writes")
    }

    fn watch(&self, address: u64, length: u64, since: Option<Stamp>) -> Watched {
        let mut m = self.0.lock().unwrap();
        if m.failed {
            return Watched::unknown();
        }
        m.epoch += 1;
        if address < AT + 8
            && address + length > AT + 6
            && let Some(index) = m.pending.take()
        {
            m.words[3] = index;
            m.written = m.epoch;
        }
        Watched {
            stamp: Some(Stamp {
                epoch: m.epoch,
                layout: m.layout,
            }),
            unchanged: since.is_some_and(|s| s.layout == m.layout && s.epoch >= m.written),
        }
    }
}

fn stage(resources: ResourcePlan) -> Stage {
    Stage {
        module: Arc::new(Module::binding(resources)),
        hash: 0,
        user_data: vec![AT as u32, 0, 8, 0],
        fetch: None,
    }
}

#[derive(Default)]
struct Reader {
    looking: Looking,
    pool: Pool,
}

impl Reader {
    fn draw(&mut self, memory: &Producer) -> Result<(StreamBytes, StreamBytes, u32), super::Error> {
        let mut resources = ResourcePlan::default();
        resources.buffers.push(BufferResource {
            value: ValueId(0),
            location: WordPath::user_data(0),
            stored: false,
            descriptor: None,
            descriptor_set: 0,
            binding: 2,
        });
        let (vertex, pixel) = (stage(resources), stage(ResourcePlan::default()));
        let draw = Draw {
            indices: Indices::Buffer {
                address: AT,
                wide: false,
                first: 0,
            },
            count: 4,
            instances: 1,
        };
        let host = HostSpans::new().copying(true);
        let device: bound::Device = (&|_| None, &|_| None, &host, None);
        self.looking.begin();
        draw_looks::look_once(
            &draw,
            (&vertex, &pixel),
            memory,
            (device, true),
            &mut self.looking,
        );
        let looked = self.looking.looked();
        let pool = &mut self.pool;
        pool.draw_begins();
        pool.looks.put(looked.answers);
        pool.draw_words.put_draw(looked.words);
        let (indices, ends) = bindings::indices(&draw, memory, pool)?;
        let bound = bindings::bound(&vertex, memory, device, pool)?;
        let (_, Bound::Storage(storage)) = bound.into_iter().next().unwrap() else {
            panic!("expected copied V#")
        };
        Ok((indices.unwrap().0, storage, ends.unwrap().1))
    }
}

#[test]
fn delayed_last_halfword_invalidates_both_caches_without_mutating_older_draws() {
    let (mut reader, producer) = (Reader::default(), Producer::default());
    producer.dispatch(122);
    reader.draw(&producer).unwrap();
    let (old, storage, high) = reader.draw(&producer).unwrap();
    assert_eq!(high, 122);
    assert!(matches!(old, StreamBytes::Kept(_)) && matches!(storage, StreamBytes::Kept(_)));
    assert_eq!(producer.0.lock().unwrap().reads, 2);
    producer.dispatch(245);
    producer.watch(AT, 6, None);
    assert_eq!(producer.0.lock().unwrap().pending, Some(245));
    let (new, copy, high) = reader.draw(&producer).unwrap();
    assert_eq!(high, 245);
    assert_eq!(&new[6..], &245u16.to_le_bytes());
    assert_eq!(*copy, *new);
    assert_eq!(&old[6..], &122u16.to_le_bytes());
    assert_eq!(*storage, *old);
    assert_eq!(reader.draw(&producer).unwrap().2, 245);
    assert_eq!(producer.0.lock().unwrap().reads, 4);
}

#[test]
fn reuse_at_the_same_address_with_a_new_layout_and_failed_producer() {
    let (mut reader, producer) = (Reader::default(), Producer::default());
    producer.dispatch(99);
    reader.draw(&producer).unwrap();
    reader.draw(&producer).unwrap();
    {
        let mut m = producer.0.lock().unwrap();
        m.layout += 1;
        m.words = [7; 4];
    }
    let (indices, storage, high) = reader.draw(&producer).unwrap();
    assert_eq!(high, 7);
    assert_eq!(*indices, *storage);
    assert_eq!(producer.0.lock().unwrap().reads, 4);
    producer.0.lock().unwrap().failed = true;
    let error = reader.draw(&producer).unwrap_err().to_string();
    assert!(error.contains("failed wait"), "{error}");
}

#[test]
fn the_observer_zero_length_read_still_propagates_a_producer_failure() {
    use crate::model::descriptors::BufferView;
    use crate::services::renderer::bound_buffer::copied;

    struct Observer(bool);
    impl GuestAccess for Observer {
        fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
            assert_eq!((address, bytes.len()), (0x868020000, 0));
            if self.0 {
                return Err(RegistryError::new("mock", "producer", "failed wait"));
            }
            Ok(())
        }

        fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
            unreachable!("read-only")
        }
    }
    let view = BufferView::from_words([0x68020000, 8, 0, 0]);
    let read = |failed| copied(&view, 1, (&Observer(failed), &mut Pool::default()));
    let error = read(true).unwrap_err().to_string();
    assert!(
        error.contains("failed wait") && error.contains("binding 1"),
        "{error}"
    );
    assert_eq!(&*read(false).unwrap(), &[0; 4]);
}
