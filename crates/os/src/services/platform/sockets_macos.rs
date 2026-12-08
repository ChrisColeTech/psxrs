//! The machine's sockets (BSD) for the guest's socket table (`net_sockets`): one `HostSocket`
//! per guest socket. A failure carries the BSD errno directly: macOS sockets already speak
//! errno, so unlike Winsock there is no `WSAE*` offset to remove, and no startup step. The guest
//! layer (`options.rs`) normalizes two option layouts to Winsock's; this arm converts back to
//! BSD's where the two differ: `SO_LINGER` is two `int`s, and the two time-outs a `timeval`.

use std::net::SocketAddr;

use super::socket_addresses_macos::{decode, encode};
use super::socket_options_macos::{option, set};
pub(crate) use super::socket_wait_macos::ready;
use super::socket_wait_macos::{EIO, check, check_size};

/// A host socket, closed when dropped.
pub(crate) struct HostSocket {
    raw: libc::c_int,
}

impl HostSocket {
    /// A new IPv4 or IPv6 stream or datagram socket of `protocol` (0 for the kind's own).
    pub(crate) fn open(v6: bool, stream: bool, protocol: i32) -> Result<Self, u32> {
        let family = if v6 { libc::AF_INET6 } else { libc::AF_INET };
        let kind = if stream {
            libc::SOCK_STREAM
        } else {
            libc::SOCK_DGRAM
        };
        // SAFETY: plain integers; the result is checked against -1.
        let raw = unsafe { libc::socket(family, kind, protocol) };
        if raw == -1 {
            return Err(super::socket_wait_macos::last_errno());
        }
        Ok(Self { raw })
    }

    pub(crate) fn bind(&self, at: SocketAddr) -> Result<(), u32> {
        let (bytes, length) = encode(at);
        // SAFETY: `bytes` holds a `sockaddr` of `length` bytes.
        check(unsafe { libc::bind(self.raw, bytes.as_ptr().cast(), length) }).map(drop)
    }

    pub(crate) fn connect(&self, to: SocketAddr) -> Result<(), u32> {
        let (bytes, length) = encode(to);
        // SAFETY: as in `bind`.
        check(unsafe { libc::connect(self.raw, bytes.as_ptr().cast(), length) }).map(drop)
    }

    /// The local address (`getsockname`), or the peer's (`getpeername`).
    pub(crate) fn address(&self, peer: bool) -> Result<SocketAddr, u32> {
        let mut bytes = [0u8; 64];
        let mut length = bytes.len() as libc::socklen_t;
        // SAFETY: `bytes` is writable for `length` bytes, which the call overwrites.
        let result = unsafe {
            if peer {
                libc::getpeername(self.raw, bytes.as_mut_ptr().cast(), &mut length)
            } else {
                libc::getsockname(self.raw, bytes.as_mut_ptr().cast(), &mut length)
            }
        };
        check(result)?;
        decode(&bytes, length as usize).ok_or(EIO)
    }

    pub(crate) fn set_option(&self, level: i32, name: i32, value: &[u8]) -> Result<(), u32> {
        set(self.raw, level, name, value)
    }

    /// Reads an option into `value`; the bytes written.
    pub(crate) fn option(&self, level: i32, name: i32, value: &mut [u8]) -> Result<usize, u32> {
        option(self.raw, level, name, value)
    }

    pub(crate) fn set_nonblocking(&self, on: bool) -> Result<(), u32> {
        // SAFETY: F_GETFL reads the flags; F_SETFL writes them.
        let flags = check(unsafe { libc::fcntl(self.raw, libc::F_GETFL) })?;
        let next = if on {
            flags | libc::O_NONBLOCK
        } else {
            flags & !libc::O_NONBLOCK
        };
        // SAFETY: the result of F_GETFL above, with O_NONBLOCK toggled.
        check(unsafe { libc::fcntl(self.raw, libc::F_SETFL, next) }).map(drop)
    }

    /// The bytes waiting to be read (`FIONREAD`).
    pub(crate) fn queued(&self) -> Result<u32, u32> {
        let mut queued: libc::c_int = 0;
        // SAFETY: `queued` is writable; FIONREAD writes the count of pending bytes.
        check(unsafe { libc::ioctl(self.raw, libc::FIONREAD, &mut queued as *mut libc::c_int) })?;
        Ok(queued.max(0) as u32)
    }

    /// Sends `bytes` (to `to` for an unconnected datagram socket); the bytes sent.
    pub(crate) fn send(
        &self,
        bytes: &[u8],
        flags: i32,
        to: Option<SocketAddr>,
    ) -> Result<usize, u32> {
        let sent = match to {
            // SAFETY: `bytes` is readable for its length.
            None => unsafe { libc::send(self.raw, bytes.as_ptr().cast(), bytes.len(), flags) },
            Some(to) => {
                let (address, size) = encode(to);
                // SAFETY: as above; `address` holds a socket address of `size` bytes.
                unsafe {
                    libc::sendto(
                        self.raw,
                        bytes.as_ptr().cast(),
                        bytes.len(),
                        flags,
                        address.as_ptr().cast(),
                        size,
                    )
                }
            }
        };
        check_size(sent).map(|sent| sent as usize)
    }

    /// Receives into `bytes`; the bytes read and the sender's address.
    pub(crate) fn receive(
        &self,
        bytes: &mut [u8],
        flags: i32,
    ) -> Result<(usize, Option<SocketAddr>), u32> {
        let mut from = [0u8; 64];
        let mut size = from.len() as libc::socklen_t;
        // SAFETY: `bytes` is writable for its length and `from` for `size`, which the call
        // updates.
        let read = unsafe {
            libc::recvfrom(
                self.raw,
                bytes.as_mut_ptr().cast(),
                bytes.len(),
                flags,
                from.as_mut_ptr().cast(),
                &mut size,
            )
        };
        let read = check_size(read)? as usize;
        Ok((read, decode(&from, size as usize)))
    }

    pub(crate) fn shutdown(&self, how: i32) -> Result<(), u32> {
        // SAFETY: plain integers.
        check(unsafe { libc::shutdown(self.raw, how) }).map(drop)
    }

    pub(crate) fn raw(&self) -> libc::c_int {
        self.raw
    }
}

impl Drop for HostSocket {
    fn drop(&mut self) {
        // SAFETY: the descriptor is owned by this value and closed once.
        unsafe { libc::close(self.raw) };
    }
}

#[cfg(test)]
#[path = "tests/sockets_macos.rs"]
mod tests;
