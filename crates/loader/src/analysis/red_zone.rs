use iced_x86::{Decoder, DecoderOptions, FlowControl};

use super::patches;
use crate::formats::address;
use crate::model::ElfImage;

pub fn is_leaf(image: &ElfImage, data: &[u8], root: u64) -> bool {
    let Some(code) = address::executable_bytes(image, data, root) else {
        return false;
    };
    let mut decoder = Decoder::with_ip(64, code, root, DecoderOptions::NONE);
    let mut uses = false;
    for _ in 0..4096 {
        if !decoder.can_decode() {
            return false;
        }
        let instruction = decoder.decode();
        if instruction.is_invalid() {
            return false;
        }
        uses |= patches::red_zone_operand(&instruction);
        match instruction.flow_control() {
            FlowControl::Next => {}
            FlowControl::Return => return uses,
            _ => return false,
        }
    }
    false
}
