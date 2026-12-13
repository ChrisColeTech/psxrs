use super::*;
use crate::model::Key;
use std::cell::Cell;

struct Layer(Cell<i32>, Cell<u64>);

fn frame(w: u32, h: u32, byte: u8) -> VideoFrame {
    VideoFrame {
        width: w,
        height: h,
        bgra: vec![byte; (w * h * 4) as usize],
    }
}

impl Surface for Layer {
    fn focus_state(&self) -> i32 {
        self.0.get()
    }
    fn show(&self, prompt: &ChoicePrompt) -> Result<VideoFrame, String> {
        self.1.set(prompt.generation);
        Ok(frame(4, 2, prompt.generation as u8))
    }
    fn hide(&self) -> Result<(), String> {
        self.1.set(0);
        Ok(())
    }
}

#[derive(Default)]
struct Plain;
impl FrontHost for Plain {
    fn touch_changed(&mut self, _: u32, _: u32, _: bool) {}
    fn focus_changed(&mut self, _: bool) {}
    fn key_down(&mut self, _: Key) {}
    fn button_changed(&mut self, _: &str, _: Button, _: bool) {}
    fn quit_requested(&mut self) {}
}

#[derive(Default)]
struct Host {
    active: Option<ChoicePrompt>,
    answered: Vec<(u64, Option<usize>)>,
}

impl FrontHost for Host {
    fn touch_changed(&mut self, _: u32, _: u32, _: bool) {}
    fn focus_changed(&mut self, _: bool) {}
    fn key_down(&mut self, _: Key) {}
    fn button_changed(&mut self, _: &str, _: Button, _: bool) {}
    fn quit_requested(&mut self) {
        self.active = None;
    }
    fn video_frame(&mut self) -> Option<VideoFrame> {
        Some(frame(20, 10, 0))
    }
    fn choice_prompt(&self) -> Option<ChoicePrompt> {
        self.active.clone()
    }
    fn answer_choice(&mut self, g: u64, row: Option<usize>) -> bool {
        if !self.active.as_ref().is_some_and(|it| it.generation == g) {
            return false;
        }
        self.active = None;
        self.answered.push((g, row));
        true
    }
}

fn prompt(generation: u64, can_cancel: bool) -> ChoicePrompt {
    ChoicePrompt {
        generation,
        title: "Pick".into(),
        rows: vec!["One".into()],
        can_cancel,
    }
}

#[test]
fn choice_hosts_opt_out_by_default() {
    assert!(!Plain.enable_choices());
    assert_eq!(Plain.choice_prompt(), None);
    assert!(!Plain.answer_choice(1, Some(0)));
}

#[test]
fn choice_requires_neutral_and_a_fresh_edge_on_the_visible_generation() {
    let layer = Layer(Cell::new(2), Cell::new(0));
    let mut host = Host::default();
    let mut choice = Choice::new(true);
    let source = input::constants::CONTROL;
    choice.button(source, Button::Cross, true);
    host.active = Some(prompt(7, true));
    for _ in 0..3 {
        choice.sync(&layer, &mut host).unwrap();
        choice.button(source, Button::Cross, true);
    }
    assert_eq!(layer.1.get(), 7);
    assert!(host.answered.is_empty());
    choice.button(source, Button::Cross, false);
    choice.sync(&layer, &mut host).unwrap();
    assert!(choice.status().contains("choice_ready 1"));
    choice.button(source, Button::Circle, true);
    choice.sync(&layer, &mut host).unwrap();
    assert_eq!(host.answered, [(7, None)]);
    assert_eq!(layer.1.get(), 0);
    host.active = Some(prompt(8, false));
    choice.sync(&layer, &mut host).unwrap();
    choice.button(source, Button::Circle, false);
    choice.sync(&layer, &mut host).unwrap();
    choice.button(source, Button::Circle, true);
    choice.sync(&layer, &mut host).unwrap();
    assert_eq!(layer.1.get(), 8);
    choice.button(source, Button::Circle, false);
    choice.sync(&layer, &mut host).unwrap();
    choice.button(source, Button::Cross, true);
    choice.sync(&layer, &mut host).unwrap();
    assert_eq!(host.answered, [(7, None), (8, Some(0))]);
}

#[test]
fn choice_focus_loss_and_stale_answer_do_not_select_the_next_generation() {
    let layer = Layer(Cell::new(2), Cell::new(0));
    let mut host = Host {
        active: Some(prompt(2, true)),
        ..Default::default()
    };
    let mut choice = Choice::new(true);
    for _ in 0..2 {
        choice.sync(&layer, &mut host).unwrap();
    }
    choice.button("pad", Button::Cross, true);
    layer.0.set(1);
    choice.sync(&layer, &mut host).unwrap();
    layer.0.set(2);
    choice.button("pad", Button::Cross, true);
    choice.sync(&layer, &mut host).unwrap();
    assert!(host.answered.is_empty());
    choice.button("pad", Button::Cross, false);
    choice.sync(&layer, &mut host).unwrap();
    choice.button("keyboard", Button::Cross, true);
    host.active = Some(prompt(3, true));
    choice.sync(&layer, &mut host).unwrap();
    assert!(host.answered.is_empty());
    assert_eq!(layer.1.get(), 3);
    host.quit_requested();
    choice.sync(&layer, &mut host).unwrap();
    assert_eq!(layer.1.get(), 0);
}

#[test]
fn choice_capture_uses_the_same_bitmap_or_refuses_a_stale_layer() {
    let mut host = Host {
        active: Some(prompt(6, true)),
        ..Default::default()
    };
    let layer = Layer(Cell::new(2), Cell::new(0));
    let mut choice = Choice::new(true);
    assert!(choice.capture(&mut host).is_none());
    choice.sync(&layer, &mut host).unwrap();
    let pic = choice.capture(&mut host).unwrap();
    assert_eq!(&pic.bgra[..4], &[0; 4]);
    assert_eq!(&pic.bgra[440..444], &[6; 4]);
    assert_eq!(host.frames().shown, 0);
    host.active = Some(prompt(7, true));
    assert!(choice.capture(&mut host).is_none());
    choice.sync(&layer, &mut host).unwrap();
    assert_eq!(choice.capture(&mut host).unwrap().bgra[440], 7);
    host.quit_requested();
    assert!(choice.capture(&mut host).is_none());
    choice.sync(&layer, &mut host).unwrap();
    assert_eq!(choice.capture(&mut host).unwrap().bgra[440], 0);
}
