//! The synthesis graph a title builds: systems, their racks, and each rack's voices with
//! their ports (where a voice's sound goes), matrices (channel levels) and play state.

use std::collections::BTreeMap;

use super::layout::{BUFFER_INFO_BYTES, RACK_HEADER_BYTES, VOICE_STRIDE};
use super::sampler::Sampler;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RackKind {
    Sampler,
    Submixer,
    Mastering,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Play {
    Empty,
    Playing,
    Paused,
    /// Stopped by an event: the voice empties at the end of the grain.
    Stopped,
}

/// One output of a voice: the voice it feeds, the level, and the matrix that spreads its
/// channels (None: the default channel map).
#[derive(Clone, Debug)]
pub(crate) struct Port {
    pub target: u64,
    pub volume: f32,
    pub matrix: Option<usize>,
}

pub(crate) struct Voice {
    pub rack: u64,
    pub kind: RackKind,
    pub channels: usize,
    pub play: Play,
    pub ports: Vec<Port>,
    pub matrices: Vec<Vec<f32>>,
    pub sampler: Sampler,
    /// Mastering: the gains of the full-band channels and of the LFE, the render buffer this
    /// voice writes, and its own output matrix (empty: channel n to channel n).
    pub gains: (f32, f32),
    pub output: usize,
    pub output_matrix: Vec<f32>,
    /// This grain, channel after channel; `sounding` when anything was mixed into it.
    pub samples: Vec<f32>,
    pub sounding: bool,
    pub rendered: bool,
}

pub(crate) struct Rack {
    pub system: u64,
    pub kind: RackKind,
    pub voices: u32,
}

pub(crate) struct System {
    pub grain: usize,
    pub rate: u32,
}

/// Everything the library holds, keyed by handle. Handles are guest addresses: a system's
/// and a rack's are their working buffers', a voice's is its slot in the rack's buffer.
#[derive(Default)]
pub(crate) struct Engine {
    pub systems: BTreeMap<u64, System>,
    pub racks: BTreeMap<u64, Rack>,
    pub voices: BTreeMap<u64, Voice>,
    /// The systems and racks whose buffer came from the title's allocator.
    pub allocated: BTreeMap<u64, Allocated>,
}

/// A buffer from the title's allocator: what its handler left in the buffer information, and
/// the handler that frees it.
#[derive(Clone, Copy)]
pub(crate) struct Allocated {
    pub info: [u8; BUFFER_INFO_BYTES],
    pub free: u64,
}

pub(crate) fn voice_handle(rack: u64, index: u32) -> u64 {
    rack + RACK_HEADER_BYTES + u64::from(index) * VOICE_STRIDE
}

impl Engine {
    /// Adds a rack with `voices` voices of `ports` ports and `matrices` matrices each.
    pub fn add_rack(&mut self, handle: u64, rack: Rack, ports: u32, matrices: u32) {
        self.remove_rack(handle);
        for index in 0..rack.voices {
            let port = Port {
                target: 0,
                volume: 1.0,
                matrix: None,
            };
            let voice = Voice {
                rack: handle,
                kind: rack.kind,
                channels: 0,
                play: Play::Empty,
                ports: vec![port; ports as usize],
                matrices: vec![Vec::new(); matrices as usize],
                sampler: Sampler::default(),
                gains: (1.0, 1.0),
                output: 0,
                output_matrix: Vec::new(),
                samples: Vec::new(),
                sounding: false,
                rendered: false,
            };
            self.voices.insert(voice_handle(handle, index), voice);
        }
        self.racks.insert(handle, rack);
    }

    /// Removes a rack and its voices. False: no such rack.
    pub fn remove_rack(&mut self, handle: u64) -> bool {
        self.voices.retain(|_, voice| voice.rack != handle);
        self.racks.remove(&handle).is_some()
    }

    /// The handles of a system's racks, in handle order.
    pub fn racks_of(&self, system: u64) -> Vec<u64> {
        let owned = self.racks.iter().filter(|(_, rack)| rack.system == system);
        owned.map(|(rack, _)| *rack).collect()
    }

    /// Removes a system and its racks. False: no such system.
    pub fn remove_system(&mut self, handle: u64) -> bool {
        for rack in self.racks_of(handle) {
            self.remove_rack(rack);
        }
        self.systems.remove(&handle).is_some()
    }

    /// The handles of every voice of a system, in handle order.
    pub fn voices_of(&self, system: u64) -> Vec<u64> {
        let owned = |voice: &Voice| {
            self.racks
                .get(&voice.rack)
                .is_some_and(|rack| rack.system == system)
        };
        self.voices
            .iter()
            .filter(|(_, voice)| owned(voice))
            .map(|(handle, _)| *handle)
            .collect()
    }
}
