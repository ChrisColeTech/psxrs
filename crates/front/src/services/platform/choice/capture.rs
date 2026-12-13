//! Compatible screenshots use the same ready-to-paint card, never desktop pixels.
use super::State;
use crate::constants::choice::NO_PICTURE;
use crate::model::VideoFrame;
use crate::services::{capture::Frame, platform::canvas};
use windows_sys::Win32::Graphics::Gdi::*;

pub(crate) fn compose(state: &State<'_>, video: Option<VideoFrame>) -> Result<Frame, String> {
    let current = &state.choice;
    let Some(popup) = &current.popup else {
        return Err(NO_PICTURE.into());
    };
    let (Some(game), Some(card)) = (video, popup.image()) else {
        return Err(NO_PICTURE.into());
    };
    let frame = composite(popup.client, &game, &card);
    if !current.matches(state.host.choice_prompt()) {
        return Err(NO_PICTURE.into());
    }
    frame.ok_or_else(|| NO_PICTURE.into())
}

pub(super) fn valid(frame: &VideoFrame) -> bool {
    frame.width > 0
        && frame.height > 0
        && frame
            .width
            .checked_mul(frame.height)
            .and_then(|n| n.checked_mul(4))
            .is_some_and(|n| n as usize == frame.bgra.len())
}

pub(super) fn composite((w, h): (u32, u32), game: &VideoFrame, card: &VideoFrame) -> Option<Frame> {
    if !valid(game) || !valid(card) || card.width > w || card.height > h {
        return None;
    }
    let (sw, sh) = (u64::from(game.width), u64::from(game.height));
    let (tw, th) = (u64::from(w), u64::from(h));
    let (width, height) = if tw * sh <= th * sw {
        (w, (tw * sh / sw) as u32)
    } else {
        ((th * sw / sh) as u32, h)
    };
    let mut ok = false;
    let frame = canvas::draw(i32::try_from(w).ok()?, i32::try_from(h).ok()?, |dc| {
        let draw = |image: &VideoFrame, x: u32, y: u32| {
            let (iw, ih) = (image.width as i32, image.height as i32);
            let info = canvas::info(iw, ih);
            // SAFETY: both top-down buffers are length checked and live for this copy.
            unsafe {
                StretchDIBits(
                    dc,
                    ((w - x) / 2) as i32,
                    ((h - y) / 2) as i32,
                    x as i32,
                    y as i32,
                    0,
                    0,
                    iw,
                    ih,
                    image.bgra.as_ptr().cast(),
                    &info,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                ) > 0
            }
        };
        // SAFETY: the canvas DC spans the entire target, including the letterbox bars.
        ok = unsafe {
            PatBlt(dc, 0, 0, w as i32, h as i32, BLACKNESS) != 0
                && SetStretchBltMode(dc, HALFTONE) != 0
        } && draw(game, width, height)
            && draw(card, card.width, card.height);
    })?;
    ok.then_some(Frame {
        width: w,
        height: h,
        bgra: frame.bgra,
    })
}

#[cfg(test)]
#[path = "../tests/choice_capture.rs"]
mod tests;
