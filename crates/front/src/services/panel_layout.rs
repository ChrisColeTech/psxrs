//! Where the panel's icon and text go, and how large they are, so that the whole text can be read
//! in any window.

/// Space between the icon and the text, and around both, in pixels.
pub const GAP: i32 = 24;
pub const MARGIN: i32 = 36;
/// The text's size at 96 DPI, and the smallest it is made to fit, in pixels.
const FONT: i32 = 20;
const SMALLEST: i32 = 14;
/// The end of a text that is too long is always kept: it says where the log is.
const KEPT_END: usize = 400;
const CUT: &str = " [...] ";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Layout {
    pub font: i32,
    /// The icon's height, its width being in proportion; 0 hides it.
    pub icon: i32,
    pub icon_top: i32,
    pub text_top: i32,
}

/// The largest text (up to 20 pixels at 96 DPI) that leaves the icon a quarter of the window, or
/// its own height when that is less; else the largest that fits without an icon; else the
/// smallest. `measure` gives the text's height at a font size.
pub fn layout(height: i32, icon: i32, dpi: u32, measure: impl Fn(i32) -> i32) -> Layout {
    let largest = (FONT * dpi as i32 / 96).max(SMALLEST);
    let room = height - 2 * MARGIN;
    let least_icon = icon.min(height / 4);
    let sizes = || (SMALLEST..=largest).rev();
    let with_icon = sizes().find(|font| measure(*font) + GAP + least_icon <= room);
    let font = with_icon
        .or_else(|| sizes().find(|font| measure(*font) <= room))
        .unwrap_or(SMALLEST);
    let text = measure(font);
    let icon = match with_icon {
        Some(_) => icon.min(room - GAP - text),
        None => 0,
    };
    let above = if icon > 0 { icon + GAP } else { 0 };
    let icon_top = ((height - above - text) / 2).max(MARGIN.min(height / 4));
    Layout {
        font,
        icon,
        icon_top,
        text_top: icon_top + above,
    }
}

/// `text`, or, when it does not fit, as much of its start as does and its end.
pub fn shorten(text: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(text) {
        return text.to_owned();
    }
    let letters: Vec<char> = text.chars().collect();
    let (start, end) = letters.split_at(letters.len().saturating_sub(KEPT_END));
    let end: String = end.iter().collect();
    let mut kept = start.len() * 3 / 4;
    while kept > 0 {
        let shorter = start[..kept].iter().collect::<String>() + CUT + &end;
        if fits(&shorter) {
            return shorter;
        }
        kept = kept * 3 / 4;
    }
    end
}

#[cfg(test)]
#[path = "tests/panel_layout.rs"]
mod tests;
