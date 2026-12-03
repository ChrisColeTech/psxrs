use std::io::{Read, Write};
use std::sync::mpsc::{Sender, sync_channel};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::{
    FlushFileBuffers, PIPE_ACCESS_DUPLEX, ReadFile, WriteFile,
};
use windows_sys::Win32::System::Pipes::*;

use crate::constants::control;
use crate::model::control::Request;
use crate::services::log::Logger;

struct Pipe(HANDLE);

// SAFETY: each connected pipe handle is moved to exactly one handler thread.
unsafe impl Send for Pipe {}

impl Read for Pipe {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let mut read = 0u32;
        // SAFETY: self owns a connected pipe and buffer is writable for its complete length.
        let ok = unsafe {
            ReadFile(
                self.0,
                buffer.as_mut_ptr(),
                buffer.len() as u32,
                &mut read,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(read as usize)
        }
    }
}

impl Write for Pipe {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        let mut written = 0u32;
        // SAFETY: self owns a connected pipe and buffer is readable for its complete length.
        let ok = unsafe {
            WriteFile(
                self.0,
                buffer.as_ptr(),
                buffer.len() as u32,
                &mut written,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(written as usize)
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        // SAFETY: self owns a connected pipe handle.
        if unsafe { FlushFileBuffers(self.0) } == 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
}

pub fn start(sender: Sender<Request>, logger: Logger) {
    let pid = std::process::id();
    let name = format!("{}{pid}", control::PIPE_PREFIX);
    logger.line(&format!("control pipe: {name}"));
    let _ = std::thread::Builder::new()
        .name("control pipe".to_string())
        .spawn(move || serve(&name, sender, logger));
}

fn serve(name: &str, sender: Sender<Request>, logger: Logger) {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    loop {
        // SAFETY: wide is NUL-terminated and security attributes are intentionally defaulted.
        let handle = unsafe {
            CreateNamedPipeW(
                wide.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                PIPE_UNLIMITED_INSTANCES,
                65_536,
                65_536,
                0,
                std::ptr::null(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            logger.line("[RED] control pipe: CreateNamedPipeW failed");
            return;
        }
        // SAFETY: handle is a fresh named-pipe server instance.
        let connected = unsafe { ConnectNamedPipe(handle, std::ptr::null_mut()) } != 0
            // SAFETY: reads the last error from the immediately preceding Win32 call.
            || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
        if !connected {
            // SAFETY: handle is owned here and has not been transferred.
            unsafe { CloseHandle(handle) };
            continue;
        }
        let pipe = Pipe(handle);
        let request_sender = sender.clone();
        let request_log = logger.clone();
        let _ = std::thread::Builder::new()
            .name("control request".to_string())
            .spawn(move || handle_request(pipe, request_sender, request_log));
    }
}

fn handle_request(mut pipe: Pipe, sender: Sender<Request>, logger: Logger) {
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 4096];
    while bytes.len() < 65_536 && !bytes.contains(&b'\n') {
        match pipe.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(count) => bytes.extend_from_slice(&buffer[..count]),
        }
    }
    let line = String::from_utf8_lossy(&bytes);
    let line = line.lines().next().unwrap_or("").trim();
    logger.line(&format!("ctl: {line}"));
    let reply = match crate::services::control::parse(line) {
        Ok(command) => exchange(command, &sender),
        Err(error) => format!("error: {error}\n"),
    };
    if let Err(error) = crate::services::reply::write(&mut pipe, &reply) {
        logger.line(&format!("{}: {error}", control::REPLY_IO));
    }
    // SAFETY: this handler owns the connected handle and no operation follows disconnect/close.
    unsafe {
        DisconnectNamedPipe(pipe.0);
        CloseHandle(pipe.0);
    }
}

#[cfg(test)]
#[path = "tests/pipe.rs"]
mod tests;

fn exchange(command: crate::model::control::Command, sender: &Sender<Request>) -> String {
    let followup = crate::services::control::followup(&command);
    let (reply_sender, reply_receiver) = sync_channel(1);
    if sender
        .send(Request {
            command,
            reply: reply_sender,
        })
        .is_err()
    {
        return "error: shell is closing\n".to_string();
    }
    if let Some((delay, command)) = followup {
        let sender = sender.clone();
        std::thread::spawn(move || {
            std::thread::sleep(delay);
            let (reply, _) = sync_channel(1);
            let _ = sender.send(Request { command, reply });
        });
    }
    reply_receiver
        .recv_timeout(std::time::Duration::from_secs(10))
        .unwrap_or_else(|_| "error: command timed out\n".to_string())
}
