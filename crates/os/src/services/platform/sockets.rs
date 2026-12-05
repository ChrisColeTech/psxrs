//! The machine's sockets (Winsock) for the guest's socket table (`net_sockets`): one
//! `HostSocket` per guest socket, its calls answering the BSD errno a failure carries. Winsock's
//! `WSAE*` codes are 10000 plus the BSD number they were taken from (`winerror.h`), so that is
//! the mapping; a code outside that range is `EIO`.

use std::net::SocketAddr;

use windows_sys::Win32::Networking::WinSock as ws;

use super::socket_addresses::{decode, encode};
pub(crate) use super::socket_wait::ready;
use super::socket_wait::{EIO, check, last_errno, started};

/// A host socket, closed when dropped.
pub(crate) struct HostSocket {
    raw: ws::SOCKET,
}

impl HostSocket {
    /// A new IPv4 or IPv6 stream or datagram socket of `protocol` (0 for the kind's own).
    pub(crate) fn open(v6: bool, stream: bool, protocol: i32) -> Result<Self, u32> {
        started()?;
        let family = i32::from(if v6 { ws::AF_INET6 } else { ws::AF_INET });
        let kind = if stream {
            ws::SOCK_STREAM
        } else {
            ws::SOCK_DGRAM
        };
        // SAFETY: plain integers; the result is checked against INVALID_SOCKET.
        let raw = unsafe { ws::socket(family, kind, protocol) };
        if raw == ws::INVALID_SOCKET {
            return Err(last_errno());
        }
        Ok(Self { raw })
    }

    pub(crate) fn bind(&self, at: SocketAddr) -> Result<(), u32> {
        let (bytes, length) = encode(at);
        // SAFETY: `bytes` holds a SOCKADDR_IN or SOCKADDR_IN6 of `length` bytes.
        check(unsafe { ws::bind(self.raw, bytes.as_ptr().cast(), length) }).map(drop)
    }

    pub(crate) fn connect(&self, to: SocketAddr) -> Result<(), u32> {
        let (bytes, length) = encode(to);
        // SAFETY: as in `bind`.
        check(unsafe { ws::connect(self.raw, bytes.as_ptr().cast(), length) }).map(drop)
    }

    /// The local address (`getsockname`), or the peer's (`getpeername`).
    pub(crate) fn address(&self, peer: bool) -> Result<SocketAddr, u32> {
        let mut bytes = [0u8; 32];
        let mut length = bytes.len() as i32;
        let pointer = bytes.as_mut_ptr().cast();
        // SAFETY: `bytes` is writable for `length` bytes, which the call updates.
        let result = unsafe {
            if peer {
                ws::getpeername(self.raw, pointer, &mut length)
            } else {
                ws::getsockname(self.raw, pointer, &mut length)
            }
        };
        check(result)?;
        decode(&bytes[..length.clamp(0, 32) as usize]).ok_or(EIO)
    }

    pub(crate) fn set_option(&self, level: i32, name: i32, value: &[u8]) -> Result<(), u32> {
        let length = value.len() as i32;
        // SAFETY: `value` is readable for `length` bytes.
        check(unsafe { ws::setsockopt(self.raw, level, name, value.as_ptr(), length) }).map(drop)
    }

    /// Reads an option into `value`; the bytes written.
    pub(crate) fn option(&self, level: i32, name: i32, value: &mut [u8]) -> Result<usize, u32> {
        let mut length = value.len() as i32;
        // SAFETY: `value` is writable for `length` bytes, which the call updates.
        check(unsafe { ws::getsockopt(self.raw, level, name, value.as_mut_ptr(), &mut length) })?;
        Ok(length.clamp(0, value.len() as i32) as usize)
    }

    pub(crate) fn set_nonblocking(&self, on: bool) -> Result<(), u32> {
        let mut value = u32::from(on);
        // SAFETY: FIONBIO reads one u32 through the pointer.
        check(unsafe { ws::ioctlsocket(self.raw, ws::FIONBIO, &mut value) }).map(drop)
    }

    /// The bytes waiting to be read (`FIONREAD`).
    pub(crate) fn queued(&self) -> Result<u32, u32> {
        let mut value = 0u32;
        // SAFETY: FIONREAD writes one u32 through the pointer.
        check(unsafe { ws::ioctlsocket(self.raw, ws::FIONREAD, &mut value) })?;
        Ok(value)
    }

    /// Sends `bytes` (to `to` for an unconnected datagram socket); the bytes sent.
    pub(crate) fn send(
        &self,
        bytes: &[u8],
        flags: i32,
        to: Option<SocketAddr>,
    ) -> Result<usize, u32> {
        let length = bytes.len().min(i32::MAX as usize) as i32;
        let sent = match to {
            // SAFETY: `bytes` is readable for `length` bytes.
            None => unsafe { ws::send(self.raw, bytes.as_ptr(), length, flags) },
            Some(to) => {
                let (address, size) = encode(to);
                // SAFETY: as above; `address` holds a socket address of `size` bytes.
                unsafe {
                    ws::sendto(
                        self.raw,
                        bytes.as_ptr(),
                        length,
                        flags,
                        address.as_ptr().cast(),
                        size,
                    )
                }
            }
        };
        check(sent).map(|sent| sent as usize)
    }

    /// Receives into `bytes`; the bytes read and the sender's address.
    pub(crate) fn receive(
        &self,
        bytes: &mut [u8],
        flags: i32,
    ) -> Result<(usize, Option<SocketAddr>), u32> {
        let length = bytes.len().min(i32::MAX as usize) as i32;
        let mut from = [0u8; 32];
        let mut size = from.len() as i32;
        // SAFETY: `bytes` is writable for `length` bytes and `from` for `size`, which the call
        // updates.
        let read = unsafe {
            let from_pointer = from.as_mut_ptr().cast();
            ws::recvfrom(
                self.raw,
                bytes.as_mut_ptr(),
                length,
                flags,
                from_pointer,
                &mut size,
            )
        };
        let read = check(read)? as usize;
        Ok((read, decode(&from[..size.clamp(0, 32) as usize])))
    }

    pub(crate) fn shutdown(&self, how: i32) -> Result<(), u32> {
        // SAFETY: plain integers.
        check(unsafe { ws::shutdown(self.raw, how) }).map(drop)
    }

    pub(crate) fn raw(&self) -> usize {
        self.raw
    }
}

impl Drop for HostSocket {
    fn drop(&mut self) {
        // SAFETY: the socket is owned by this value and closed once.
        unsafe { ws::closesocket(self.raw) };
    }
}
