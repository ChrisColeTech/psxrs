//! libSceGnmDriver's submit calls. `sceGnmSubmitCommandBuffers(count, dcbs, dcb_sizes, ccbs,
//! ccb_sizes)` hands `count` draw command buffers, each with its optional constant command
//! buffer, to the GPU, which executes them before the call returns; the end-of-pipe interrupts
//! they raise are delivered to the event queues. Before a frame's first buffer the driver sends
//! the hardware defaults itself. `sceGnmSubmitAndFlipCommandBuffers(..., video, buffer, mode,
//! argument)` first turns the last buffer's flip request into packets
//! (`gnm_flip_request.rs`), submits, and flips the display buffer. `sceGnmSubmitDone` ends the
//! frame; `sceGnmAreSubmitsAllowed` answers 1 (nothing here defers a submit).
//! reference-matched: shadPS4Plus `gnmdriver/gnmdriver.cpp:158-161`, `:2137-2163`,
//! `:2165-2269` (null arrays, a zero size, or a size over 0x3ffffc bytes: 0x80d11000; the
//! defaults by SDK version), `:2278-2289`, `:2053-2075` (a full flip queue is 0x80d11081; any
//! other flip error is returned as it is).

use std::sync::Arc;

use crate::gnm_events::{Driver, GnmDriver};
use crate::gnm_packets::{read, sequence, write};
use crate::gnm_submit_buffers::{INVALID_BUFFERS, Pairs, pairs};
use crate::video_out::VideoOut;
use crate::video_out_constants::{FLIP_QUEUE_FULL, HANDLE, INVALID_HANDLE};
use crate::video_out_port::State;
use crate::{Args, GraphicsEvent, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceGnmDriver";
const FLIP_FULL: u64 = 0x80d1_1081;
/// Titles built with an SDK from this version get the 3.50 hardware defaults.
const SDK_350_DEFAULTS: u32 = 0x0400_0000;

struct Submit {
    driver: Arc<Driver>,
    video: State,
    process_parameters: Option<u64>,
}

/// Registers the submit calls: `video` is flipped by submit-and-flip, and the main
/// executable's process parameters (their mapped address) say which SDK built the title.
pub fn register_gnm_submit(
    registry: &mut Registry,
    driver: &GnmDriver,
    video: &VideoOut,
    process_parameters: Option<u64>,
) -> Result<(), RegistryError> {
    let state = Arc::new(Submit {
        driver: Arc::clone(&driver.0),
        video: Arc::clone(&video.0),
        process_parameters,
    });
    // A host that runs submits on its own thread raises their interrupts there, in order.
    let raising = Arc::clone(&driver.0);
    video.0.host.attach_events(Arc::new(move |event| {
        let GraphicsEvent::EndOfPipe { ident } = event;
        raising.raise(ident)
    }));
    type Call = fn(&Submit, &dyn Args) -> Result<u64, RegistryError>;
    let calls: [(&str, &str, usize, Call); 4] = [
        (
            "zwY0YV91TTI",
            "sceGnmSubmitCommandBuffers",
            5,
            Submit::submit,
        ),
        (
            "xbxNatawohc",
            "sceGnmSubmitAndFlipCommandBuffers",
            9,
            Submit::submit_and_flip,
        ),
        ("yvZ73uQUqrk", "sceGnmSubmitDone", 0, Submit::done),
        ("b08AgtPlHPg", "sceGnmAreSubmitsAllowed", 0, |_, _| Ok(1)),
    ];
    for (nid, name, arity, call) in calls {
        let state = Arc::clone(&state);
        let function = Arc::new(move |args: &dyn Args| call(&state, args).map(Value::Integer));
        registry.register_with_arity(LIBRARY, nid, name, arity, function)?;
    }
    Ok(())
}

fn poisoned() -> RegistryError {
    RegistryError::new(LIBRARY, "frame", "lock poisoned")
}

impl Submit {
    /// Sends the hardware defaults if this is the frame's first submit, executes the buffers
    /// and delivers their interrupts.
    fn run(&self, args: &dyn Args, buffers: &Pairs) -> Result<(), RegistryError> {
        let host = &self.video.host;
        let memory = &*self.video.memory;
        {
            let mut open = self.driver.frame_open.lock().map_err(|_| poisoned())?;
            if !*open {
                host.execute(&self.defaults(args)?, memory)?;
                *open = true;
            }
        }
        for event in host.submit(buffers, memory)? {
            let GraphicsEvent::EndOfPipe { ident } = event;
            self.driver.raise(ident)?;
        }
        Ok(())
    }

    /// The packets the driver sends before a frame's first buffer, by the title's SDK version.
    fn defaults(&self, args: &dyn Args) -> Result<Vec<u32>, RegistryError> {
        let refuse = |detail: String| RegistryError::new("Unimplemented", "sceGnmSubmit", detail);
        let parameters = self
            .process_parameters
            .ok_or_else(|| refuse("the title has no process parameters (SDK version)".into()))?;
        let version = read(args, parameters + 0x10, 1)?[0];
        if version < SDK_350_DEFAULTS {
            let detail = format!("the hardware defaults of SDK {version:#x} are not tabled");
            return Err(refuse(detail));
        }
        let mut words = vec![0xc000_1200, 0];
        words.extend(sequence("hardware_350")?);
        Ok(words)
    }

    fn submit(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        match pairs(args)? {
            Ok(buffers) => self.run(args, &buffers).map(|()| 0),
            Err(code) => Ok(code),
        }
    }

    fn submit_and_flip(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let buffers = match pairs(args)? {
            Ok(buffers) => buffers,
            Err(code) => return Ok(code),
        };
        let stack = |index| args.stack(index).unwrap_or(0);
        let handle = args.integer(5).unwrap_or(0) as u32;
        let (index, argument) = (stack(0) as u32 as i32, stack(2) as i64);
        let Some((last, _)) = buffers.last() else {
            return Ok(INVALID_BUFFERS);
        };
        if u64::from(handle) != HANDLE {
            return Ok(INVALID_HANDLE);
        }
        match crate::video_out_flip::accepted(&self.video, index)? {
            Err(FLIP_QUEUE_FULL) => return Ok(FLIP_FULL),
            Err(code) => return Ok(code),
            Ok(_) => {}
        }
        let request = crate::gnm_flip_request::WORDS;
        let end = last.address + u64::from(last.bytes);
        let (Some(at), Ok(slot)) = (end.checked_sub(request as u64 * 4), u64::try_from(index))
        else {
            let detail = format!("a flip of buffer {index} from a {}-byte buffer", last.bytes);
            let name = "sceGnmSubmitAndFlipCommandBuffers";
            return Err(RegistryError::new("Unimplemented", name, detail));
        };
        let mut words = read(args, at, request)?;
        let labels = self.video.port()?.labels;
        crate::gnm_flip_request::patch(&mut words, labels + slot * 8)?;
        write(args, at, &words)?;
        self.run(args, &buffers)?;
        crate::video_out_flip::submit(&self.video, index, argument, true)
    }

    fn done(&self, _: &dyn Args) -> Result<u64, RegistryError> {
        self.video.host.frame_done()?;
        *self.driver.frame_open.lock().map_err(|_| poisoned())? = false;
        Ok(0)
    }
}
