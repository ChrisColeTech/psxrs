//! Memory DCs only. No window, GPU or desktop capture.
use super::{VideoFrame, composite};
use crate::model::host::ChoicePrompt;
use crate::services::platform::choice::{Choice, card::Layout};

fn prompt() -> ChoicePrompt {
    ChoicePrompt {
        generation: 77,
        title: "Save & Continue".to_owned(),
        rows: vec!["New Save".to_owned()],
        can_cancel: true,
    }
}

#[test]
fn the_painted_card_is_visible_and_identical_in_the_composite() {
    for (w, h, dpi) in [(640, 480, 96), (1280, 720, 288), (1600, 900, 288)] {
        assert!(Layout::ready(w, h, dpi));
        let layout = Layout::fit(w, h, dpi, 1).unwrap();
        let card = layout.draw(&prompt(), 0).unwrap();
        let stride = card.width as usize * 4;
        let lines = card.bgra.chunks_exact(stride * card.height as usize / 3);
        for line in lines {
            let pixels = line.as_chunks::<4>().0;
            assert!(pixels.iter().filter(|p| **p != pixels[0]).count() > 50);
        }
        let game = VideoFrame {
            width: 16,
            height: 9,
            bgra: [19, 33, 55, 255].repeat(144),
        };
        let result = composite((w as u32, h as u32), &game, &card).unwrap();
        assert_eq!((result.width, result.height), (w as u32, h as u32));
        let left = (w as usize - card.width as usize) / 2;
        let top = (h as usize - card.height as usize) / 2;
        for (i, line) in card.bgra.chunks_exact(stride).enumerate() {
            let at = ((top + i) * w as usize + left) * 4;
            assert_eq!(&result.bgra[at..at + stride], line);
        }
        if h == 480 {
            assert_eq!(result.bgra[..4], [0, 0, 0, 255]);
            assert_eq!(result.bgra[640 * 80 * 4..][..4], [19, 33, 55, 255]);
        }
        assert_eq!(game.bgra, [19, 33, 55, 255].repeat(144));
    }
}

#[test]
fn no_back_hint_without_permission_and_no_hidden_or_unreadable_answers() {
    let mut request = prompt();
    let layout = Layout::fit(800, 600, 96, 1).unwrap();
    let back = layout.draw(&request, 0).unwrap();
    request.can_cancel = false;
    let only = layout.draw(&request, 0).unwrap();
    assert_ne!(back, only);
    request.rows[0] = "    ".into();
    assert!(layout.draw(&request, 0).is_none());
    request.rows[0] = "long".repeat(100);
    assert!(layout.draw(&request, 0).is_none());
    assert!(Layout::fit(800, 600, 96, 0).is_none());
    assert!(Layout::fit(32, 1, 288, 1).is_none());
    assert!(!Layout::ready(32, 1, 288));
    assert!(!Layout::ready(800, 600, u32::MAX));
    assert!(layout.draw(&prompt(), 1).is_none());
    assert!(composite((1, 1), &back, &only).is_none());
    let mut damaged = back;
    damaged.bgra.pop();
    assert!(composite((800, 600), &damaged, &only).is_none());
}

#[test]
fn reject_capture_if_the_prompt_changed_during_readback() {
    let mut choice = Choice {
        prompt: Some(prompt()),
        ..Choice::default()
    };
    assert!(!choice.matches(Some(prompt())));
    choice.visible = true;
    assert!(choice.matches(Some(prompt())));
    let mut newer = prompt();
    newer.generation += 1;
    assert!(!choice.matches(Some(newer)));
    assert!(!choice.matches(None));
}
