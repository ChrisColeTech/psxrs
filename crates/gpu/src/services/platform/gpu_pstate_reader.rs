//! IOReport's GPU performance-state residency (`gpu_pstate.rs`): one subscription to the
//! "GPU Performance States" channels, sampled once a window; the delta from the sample before
//! gives each state's residency in that window.

use std::ffi::{CStr, c_char, c_void};

type Dict = *const c_void;
type MutDict = *mut c_void;
type Str = *const c_void;

const UTF8: u32 = 0x0800_0100;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithCString(alloc: *const c_void, text: *const c_char, encoding: u32) -> Str;
    fn CFStringGetCString(text: Str, buffer: *mut c_char, size: isize, encoding: u32) -> u8;
    fn CFDictionaryCreateMutableCopy(alloc: *const c_void, capacity: isize, from: Dict) -> MutDict;
    fn CFDictionaryGetValue(dict: Dict, key: *const c_void) -> *const c_void;
    fn CFArrayGetCount(array: *const c_void) -> isize;
    fn CFArrayGetValueAtIndex(array: *const c_void, at: isize) -> *const c_void;
    fn CFRelease(object: *const c_void);
}

#[link(name = "IOReport")]
unsafe extern "C" {
    fn IOReportCopyChannelsInGroup(group: Str, subgroup: Str, a: u64, b: u64, c: u64) -> Dict;
    fn IOReportCreateSubscription(
        a: *const c_void,
        channels: MutDict,
        subscribed: *mut MutDict,
        d: u64,
        e: *const c_void,
    ) -> *const c_void;
    fn IOReportCreateSamples(subscription: *const c_void, channels: MutDict, a: Str) -> Dict;
    fn IOReportCreateSamplesDelta(before: Dict, after: Dict, a: Str) -> Dict;
    fn IOReportChannelGetChannelName(channel: Dict) -> Str;
    fn IOReportStateGetCount(channel: Dict) -> i32;
    fn IOReportStateGetResidency(channel: Dict, at: i32) -> i64;
}

/// A CoreFoundation string of `text`, owned by the caller.
fn string(text: &CStr) -> Str {
    // SAFETY: `text` is nul-terminated UTF-8; a null allocator is the default one.
    unsafe { CFStringCreateWithCString(std::ptr::null(), text.as_ptr(), UTF8) }
}

/// The subscription, its channels and the last sample.
pub(in crate::services::platform) struct Reader {
    subscription: *const c_void,
    channels: MutDict,
    last: Dict,
}

// SAFETY: a reader's CoreFoundation objects are used by one thread at a time (under
// `gpu_pstate`'s mutex, or by the keep-alive's own thread, which owns its reader), and
// CoreFoundation objects may be used from any thread.
unsafe impl Send for Reader {}

impl Reader {
    /// The subscription; `None` where the host has no such channels.
    pub(in crate::services::platform) fn open() -> Option<Self> {
        let (group, subgroup) = (string(c"GPU Stats"), string(c"GPU Performance States"));
        // SAFETY: both strings are live; the result is ours to release.
        let found = unsafe { IOReportCopyChannelsInGroup(group, subgroup, 0, 0, 0) };
        for made in [group, subgroup].into_iter().filter(|it| !it.is_null()) {
            // SAFETY: made above and not used again.
            unsafe { CFRelease(made) };
        }
        if found.is_null() {
            return None;
        }
        // SAFETY: `found` is a live dictionary; the copy is ours.
        let channels = unsafe { CFDictionaryCreateMutableCopy(std::ptr::null(), 0, found) };
        // SAFETY: `found` is not used again.
        unsafe { CFRelease(found) };
        let mut subscribed: MutDict = std::ptr::null_mut();
        // SAFETY: `channels` is live; `subscribed` receives the channels the subscription has.
        let subscription = unsafe {
            IOReportCreateSubscription(
                std::ptr::null(),
                channels,
                &mut subscribed,
                0,
                std::ptr::null(),
            )
        };
        if subscription.is_null() || subscribed.is_null() {
            return None;
        }
        // SAFETY: the subscription and its channels are live.
        let last = unsafe { IOReportCreateSamples(subscription, subscribed, std::ptr::null()) };
        (!last.is_null()).then_some(Reader {
            subscription,
            channels: subscribed,
            last,
        })
    }

    /// Each state's residency since the last call, state 0 first.
    pub(in crate::services::platform) fn window(&mut self) -> Option<Vec<i64>> {
        // SAFETY: the subscription and its channels are live for the reader's life.
        let now =
            unsafe { IOReportCreateSamples(self.subscription, self.channels, std::ptr::null()) };
        if now.is_null() {
            return None;
        }
        // SAFETY: both samples are live dictionaries of this subscription.
        let delta = unsafe { IOReportCreateSamplesDelta(self.last, now, std::ptr::null()) };
        // SAFETY: the previous sample is replaced and not used again.
        unsafe { CFRelease(self.last) };
        self.last = now;
        if delta.is_null() {
            return None;
        }
        let residency = gpuph(delta);
        // SAFETY: the delta is ours and not used again.
        unsafe { CFRelease(delta) };
        residency
    }
}

/// The `GPUPH` channel's residency in `delta`.
fn gpuph(delta: Dict) -> Option<Vec<i64>> {
    let key = string(c"IOReportChannels");
    // SAFETY: `delta` is a live samples dictionary; the key is a live string.
    let list = unsafe { CFDictionaryGetValue(delta, key) };
    // SAFETY: the key is not used again.
    unsafe { CFRelease(key) };
    if list.is_null() {
        return None;
    }
    // SAFETY: the value under "IOReportChannels" is an array of channel dictionaries.
    let count = unsafe { CFArrayGetCount(list) };
    (0..count).find_map(|at| {
        // SAFETY: `at` is within the array.
        let channel = unsafe { CFArrayGetValueAtIndex(list, at) };
        (name(channel).as_deref() == Some("GPUPH")).then(|| states(channel))
    })
}

/// A channel's name.
fn name(channel: Dict) -> Option<String> {
    // SAFETY: `channel` is a live channel dictionary; its name is borrowed, not released.
    let text = unsafe { IOReportChannelGetChannelName(channel) };
    if text.is_null() {
        return None;
    }
    let mut buffer = [0 as c_char; 64];
    // SAFETY: the buffer's length is passed; the call nul-terminates what it writes.
    let done = unsafe { CFStringGetCString(text, buffer.as_mut_ptr(), 64, UTF8) };
    if done == 0 {
        return None;
    }
    // SAFETY: on success the buffer holds a nul-terminated string.
    let text = unsafe { CStr::from_ptr(buffer.as_ptr()) };
    Some(text.to_string_lossy().into())
}

/// A state channel's residency in each of its states.
fn states(channel: Dict) -> Vec<i64> {
    // SAFETY: `channel` is a live state channel.
    let count = unsafe { IOReportStateGetCount(channel) }.max(0);
    // SAFETY: each index is below the channel's state count.
    (0..count)
        .map(|at| unsafe { IOReportStateGetResidency(channel, at) })
        .collect()
}
