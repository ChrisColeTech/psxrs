//! An image dispatch made later has its stored slots' order words written on the recorder's
//! thread, where `bound` left them: each slot after the user words, the order word in it.

use std::sync::{Arc, Mutex};

use super::super::held;
use super::order_at;
use shader::wave_layout::{PARAM_SLOT_WORDS, PARAM_STORE_ORDER_WORD, PARAM_USER_WORDS};

/// The params as `bound` lays them out: the user words, then a slot each, its order word
/// marked with the slot's number.
fn laid_out(slots: usize) -> Vec<u32> {
    let mut params = vec![0; PARAM_USER_WORDS as usize];
    for slot in 0..slots {
        let mut words = vec![u32::MAX; PARAM_SLOT_WORDS as usize];
        words[PARAM_STORE_ORDER_WORD as usize] = slot as u32;
        params.extend(words);
    }
    params
}

#[test]
fn each_stored_slots_order_word_is_found_in_its_own_slot() {
    let params = laid_out(4);
    for slot in 0..4 {
        assert_eq!(params[order_at(slot)], slot as u32);
    }
    assert!(order_at(4) >= params.len(), "past the last slot");
}

#[test]
fn a_poisoned_shared_lock_is_an_error_by_name() {
    let shared = Arc::new(Mutex::new(0_u32));
    let poisoner = Arc::clone(&shared);
    let _ = std::thread::spawn(move || {
        let _held = poisoner.lock();
        panic!("poisons the lock");
    })
    .join();
    let error = held(&shared).err().map(|it| it.to_string());
    assert!(error.is_some_and(|it| it.contains("poisoned")));
}
