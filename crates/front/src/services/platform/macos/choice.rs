//! An answer belongs to the layer actually displayed, never to a newly arrived request.
use super::Window;
use crate::model::{FrontHost, VideoFrame, host::ChoicePrompt};
use input::Button;
use std::collections::HashSet;

pub(super) trait Surface {
    fn focus_state(&self) -> i32;
    fn show(&self, prompt: &ChoicePrompt) -> Result<VideoFrame, String>;
    fn hide(&self) -> Result<(), String>;
}

impl Surface for Window {
    fn focus_state(&self) -> i32 {
        self.choice_focus()
    }
    fn show(&self, prompt: &ChoicePrompt) -> Result<VideoFrame, String> {
        self.display_choice(prompt)
    }
    fn hide(&self) -> Result<(), String> {
        self.hide_choice()
    }
}

struct Visible {
    prompt: ChoicePrompt,
    pixels: VideoFrame,
}

#[derive(Default)]
pub struct Choice {
    enabled: bool,
    visible: Option<Visible>,
    held: HashSet<(String, Button)>,
    pending: Option<(u64, Option<usize>)>,
    focus: i32,
    armed: bool,
}

impl Choice {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            ..Self::default()
        }
    }

    pub(super) fn focus(&mut self, window: &impl Surface) {
        if self.enabled {
            self.set_focus(window.focus_state());
        }
    }

    fn set_focus(&mut self, focus: i32) {
        if focus != self.focus {
            self.armed = false;
            self.pending = None;
            self.focus = focus;
        }
    }

    /// Observe transitions even before Open. Input still reaches the host's neutral
    /// pad gate so it can suppress held controls until their matching releases.
    pub fn button(&mut self, source: &str, button: Button, down: bool) {
        if !self.enabled || !matches!(button, Button::Cross | Button::Circle) {
            return;
        }
        let key = (source.to_owned(), button);
        if !down {
            self.held.remove(&key);
            return;
        }
        let clear = self.held.is_empty();
        if !self.held.insert(key) || !clear || !self.armed {
            return;
        }
        self.armed = false;
        if self.focus < 2 && source != input::constants::CONTROL {
            return;
        }
        if let Some(shown) = &self.visible {
            let row = (button == Button::Cross).then_some(0);
            if row.is_some() || shown.prompt.can_cancel {
                self.pending = Some((shown.prompt.generation, row));
            }
        }
    }

    fn generation(&self) -> Option<u64> {
        self.visible.as_ref().map(|v| v.prompt.generation)
    }

    pub(super) fn sync(
        &mut self,
        window: &impl Surface,
        host: &mut dyn FrontHost,
    ) -> Result<(), String> {
        if !self.enabled {
            return Ok(());
        }
        self.focus(window);
        if let Some((generation, row)) = self.pending.take() {
            host.answer_choice(generation, row);
        }
        let next = host.choice_prompt();
        if self.generation() == next.as_ref().map(|p| p.generation) {
            self.armed = self.visible.is_some() && self.focus > 0 && self.held.is_empty();
            return Ok(());
        }
        self.armed = false;
        self.visible = match next {
            Some(prompt) => {
                let pixels = window.show(&prompt)?;
                Some(Visible { prompt, pixels })
            }
            None => {
                window.hide()?;
                None
            }
        };
        Ok(())
    }

    pub fn status(&self) -> String {
        self.generation().map_or_else(String::new, |g| {
            format!(
                "choice_generation {g}\nchoice_ready {}\n",
                u8::from(self.armed)
            )
        })
    }

    /// Recheck after readback: a withdrawn or not-yet-painted prompt cannot be
    /// represented by the old layer. Do not change the presenter's retained image.
    pub fn capture(&self, host: &mut dyn FrontHost) -> Option<VideoFrame> {
        let mut frame = host.video_frame()?;
        if self.enabled && self.generation() != host.choice_prompt().map(|p| p.generation) {
            return None;
        }
        if let Some(shown) = &self.visible {
            composite(&mut frame, &shown.pixels)?;
        }
        Some(frame)
    }
}

fn composite(frame: &mut VideoFrame, layer: &VideoFrame) -> Option<()> {
    let (w, h) = (frame.width as usize, frame.height as usize);
    let (sw, sh) = (layer.width as usize, layer.height as usize);
    if w.min(h).min(sw).min(sh) == 0
        || frame.bgra.len() != w.checked_mul(h)?.checked_mul(4)?
        || layer.bgra.len() != sw.checked_mul(sh)?.checked_mul(4)?
    {
        return None;
    }
    // Same centered 70% aspect-fit rectangle as the window layer.
    let scale = (w as f64 / sw as f64).min(h as f64 / sh as f64) * 0.7;
    let width = (sw as f64 * scale).round().max(1.) as usize;
    let height = (sh as f64 * scale).round().max(1.) as usize;
    for y in 0..height {
        let row = ((h - height) / 2 + y) * w + (w - width) / 2;
        for x in 0..width {
            let src = (y * sh / height * sw + x * sw / width) * 4;
            let dst = (row + x) * 4;
            frame.bgra[dst..dst + 4].copy_from_slice(&layer.bgra[src..src + 4]);
        }
    }
    Some(())
}

#[cfg(test)]
#[path = "tests/choice.rs"]
mod tests;
