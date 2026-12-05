//! AudioOut2's records: users, contexts (each with its queue and its host stream), ports
//! (each with the PCM set since the last push), speaker arrays and 3D latencies.
//!
//! PCM set with `PortSetAttributes(PCM)` is copied and queued: every buffer set between two
//! pushes plays, one per grain, in order (at most `PENDING_MAX` wait). A push without a new
//! buffer plays the last one again only for a port that has always been given the same
//! buffer (a title that rewrites one buffer in place); a port whose buffers move on plays
//! silence. reference-matched: rps5e `ps5hle/audio/audio_out2.rs:14-22,287-325`.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use super::format::{CHANNELS_MAX, Layout, Route};
use super::mix::Mix;
use super::pace::Queue;
use crate::AudioSink;

/// PCM buffers a port keeps between pushes; past this the oldest goes.
const PENDING_MAX: usize = 256;

pub(crate) type Sink = Arc<Mutex<Box<dyn AudioSink>>>;

pub(crate) struct Context {
    pub handle: u64,
    pub frames: u32,
    pub max_ports: u32,
    pub max_objects: u32,
    pub queue: Queue,
    pub sink: Sink,
    /// The context attributes set, by id: the value's size. None changes the stereo mix.
    pub attributes: Vec<(u32, u64)>,
}

pub(crate) struct Port {
    pub handle: u64,
    pub context: u64,
    pub user: u64,
    pub port_type: u16,
    pub route: Route,
    pub layout: Layout,
    pub gains: [f32; CHANNELS_MAX],
    pub ambisonics: u32,
    /// An object's attributes other than its PCM hold from its PCM to the next advance.
    pub locked: bool,
    /// The grain being pushed (empty: silence).
    pub playing: Vec<u8>,
    /// PCM set since the last push, oldest first (empty: a null PCM pointer).
    pub pending: VecDeque<Vec<u8>>,
    pub last_address: u64,
    pub repeat: bool,
}

impl Port {
    /// Moves to the next grain's PCM: the oldest set, else the last one again if the port
    /// repeats it, else silence.
    pub fn advance(&mut self) {
        match self.pending.pop_front() {
            Some(next) => self.playing = next,
            None if self.repeat => {}
            None => self.playing.clear(),
        }
    }

    /// Queues PCM set at `address` (`pcm` empty for a null pointer).
    pub fn queue(&mut self, address: u64, pcm: Vec<u8>) {
        self.pending.push_back(pcm);
        if self.pending.len() > PENDING_MAX {
            self.pending.pop_front();
        }
        let same = self.last_address == 0 || self.last_address == address;
        self.repeat = address != 0 && same;
        if address != 0 {
            self.last_address = address;
        }
    }
}

#[derive(Default)]
pub(crate) struct State {
    pub initialized: bool,
    pub users: Vec<u64>,
    pub next_user: u64,
    pub contexts: Vec<Context>,
    pub next_context: u64,
    pub ports: Vec<Port>,
    pub next_port: u64,
    /// Live speaker arrays: their handles, the memory the title gave each.
    pub arrays: Vec<u64>,
    /// (user, output, latency in microseconds).
    pub latencies: Vec<(u32, u32, u32)>,
    /// Whether the log has said that haptics ports are not played.
    pub haptics_said: bool,
    /// Port attribute ids the stereo mix does not use, said once each in the log.
    pub unused_said: Vec<u32>,
}

impl State {
    pub fn context(&mut self, handle: u64) -> Option<&mut Context> {
        self.contexts
            .iter_mut()
            .find(|context| context.handle == handle)
    }

    pub fn port(&mut self, handle: u64) -> Option<&mut Port> {
        self.ports.iter_mut().find(|port| port.handle == handle)
    }

    /// A context's next grain and its stream: every port moved to its next PCM and mixed.
    pub fn grain(&mut self, handle: u64) -> Option<(Sink, Vec<i16>)> {
        let context = self.context(handle)?;
        let (frames, sink) = (context.frames as usize, Arc::clone(&context.sink));
        let mut mix = Mix::new(frames);
        let mut haptics = false;
        for port in self.ports.iter_mut().filter(|port| port.context == handle) {
            port.advance();
            if port.playing.is_empty() {
                continue;
            }
            let gains = &port.gains[..port.layout.channels];
            match port.route {
                Route::Mix => mix.add_bed(port.layout, &port.playing, gains),
                Route::Object => {
                    mix.add_object(port.layout, &port.playing, gains[0], port.ambisonics);
                }
                Route::Haptics => haptics = true,
            }
        }
        if haptics && !std::mem::replace(&mut self.haptics_said, true) {
            eprintln!("audio out2: the pad's haptics ports are not played (the host pad has none)");
        }
        Some((sink, mix.to_pcm()))
    }
}
