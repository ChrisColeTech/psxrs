//! The players a title holds: each one's settings, the state it drives with start, stop,
//! pause and resume, and its movie.

use std::collections::BTreeMap;

use super::layout::InitData;
use super::movie::Movie;

/// Handles are tokens, not addresses: a title only passes them back.
const HANDLE_BASE: u64 = 0x4156_0000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum State {
    Initial,
    Ready,
    Playing,
    Paused,
    Stopped,
    Ended,
}

/// Guest buffers handed out in turn: the one a title was given stays untouched until the
/// ring comes back to it.
#[derive(Debug, Default)]
pub(crate) struct Ring {
    pub addresses: Vec<u64>,
    next: usize,
}

impl Ring {
    pub(crate) fn new(addresses: Vec<u64>) -> Self {
        Self { addresses, next: 0 }
    }

    pub(crate) fn take(&mut self) -> Option<u64> {
        let address = *self.addresses.get(self.next)?;
        self.next = (self.next + 1) % self.addresses.len();
        Some(address)
    }
}

pub(crate) struct Player {
    pub init: InitData,
    /// Pictures are not padded to whole macroblocks (asked for by the post-init data).
    pub unpadded: bool,
    pub looping: bool,
    pub state: State,
    pub movie: Option<Movie>,
}

impl Player {
    /// What `sceAvPlayerIsActive` answers.
    pub(crate) fn active(&self) -> bool {
        self.movie.is_some() && !matches!(self.state, State::Stopped | State::Ended)
    }
}

#[derive(Default)]
pub(crate) struct Players {
    players: BTreeMap<u64, Player>,
    created: u64,
}

impl Players {
    /// A new player's handle.
    pub(crate) fn create(&mut self, init: InitData) -> u64 {
        self.created += 1;
        let handle = HANDLE_BASE + self.created;
        let player = Player {
            init,
            unpadded: false,
            looping: false,
            state: State::Initial,
            movie: None,
        };
        self.players.insert(handle, player);
        handle
    }

    pub(crate) fn get(&mut self, handle: u64) -> Option<&mut Player> {
        self.players.get_mut(&handle)
    }

    pub(crate) fn remove(&mut self, handle: u64) -> Option<Player> {
        self.players.remove(&handle)
    }
}
