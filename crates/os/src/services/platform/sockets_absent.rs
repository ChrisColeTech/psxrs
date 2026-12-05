//! Hosts other than Windows have no socket service yet: opening a socket answers
//! `EOPNOTSUPP`, and the table never holds a host socket.

use std::net::SocketAddr;
use std::time::Duration;

const EOPNOTSUPP: u32 = 45;

/// No value of this type exists on this host.
pub(crate) enum HostSocket {}

impl HostSocket {
    pub(crate) fn open(_v6: bool, _stream: bool, _protocol: i32) -> Result<Self, u32> {
        Err(EOPNOTSUPP)
    }
    pub(crate) fn bind(&self, _at: SocketAddr) -> Result<(), u32> {
        match *self {}
    }
    pub(crate) fn connect(&self, _to: SocketAddr) -> Result<(), u32> {
        match *self {}
    }
    pub(crate) fn address(&self, _peer: bool) -> Result<SocketAddr, u32> {
        match *self {}
    }
    pub(crate) fn set_option(&self, _level: i32, _name: i32, _value: &[u8]) -> Result<(), u32> {
        match *self {}
    }
    pub(crate) fn option(&self, _level: i32, _name: i32, _value: &mut [u8]) -> Result<usize, u32> {
        match *self {}
    }
    pub(crate) fn set_nonblocking(&self, _on: bool) -> Result<(), u32> {
        match *self {}
    }
    pub(crate) fn queued(&self) -> Result<u32, u32> {
        match *self {}
    }
    pub(crate) fn send(&self, _: &[u8], _: i32, _: Option<SocketAddr>) -> Result<usize, u32> {
        match *self {}
    }
    pub(crate) fn receive(&self, _: &mut [u8], _: i32) -> Result<(usize, Option<SocketAddr>), u32> {
        match *self {}
    }
    pub(crate) fn shutdown(&self, _how: i32) -> Result<(), u32> {
        match *self {}
    }
}

pub(crate) fn ready(
    _sets: [&[&HostSocket]; 3],
    _timeout: Option<Duration>,
) -> Result<[Vec<bool>; 3], u32> {
    Err(EOPNOTSUPP)
}
