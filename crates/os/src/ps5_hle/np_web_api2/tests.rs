#![allow(clippy::expect_used, clippy::unwrap_used)]

//! libSceNpWebApi2 signed out: ids that name their parents, the checks and their codes, a
//! send that finds the user signed out, and no response or push context.

use std::sync::{Arc, Mutex};

use super::{Call, State, WebApi2};
use crate::{Args, RegistryError};

struct Guest {
    integers: Vec<u64>,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Args for Guest {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }
    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }
    fn stack(&self, _: usize) -> Option<u64> {
        None
    }
    fn read_memory(&self, address: u64, out: &mut [u8]) -> Result<(), RegistryError> {
        let memory = self.memory.lock().unwrap();
        let bytes = memory.get(address as usize..address as usize + out.len());
        out.copy_from_slice(bytes.ok_or_else(|| RegistryError::new("t", "read", ""))?);
        Ok(())
    }
    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let mut memory = self.memory.lock().unwrap();
        let place = memory.get_mut(address as usize..address as usize + bytes.len());
        place
            .ok_or_else(|| RegistryError::new("t", "write", ""))?
            .copy_from_slice(bytes);
        Ok(())
    }
}

const TEXT: u64 = 0x100;
const OUT: u64 = 0x200;
const CONTENT: u64 = 0x300;
const INFO: u64 = 0x400;

#[test]
fn contexts_requests_and_a_signed_out_send() {
    let api = WebApi2 {
        state: Mutex::new(State::default()),
    };
    let memory = Arc::new(Mutex::new(vec![0u8; 0x1000]));
    memory.lock().unwrap()[TEXT as usize..TEXT as usize + 5].copy_from_slice(b"game\0");
    let call = |function: Call, integers: &[u64]| {
        let guest = Guest {
            integers: integers.to_vec(),
            memory: Arc::clone(&memory),
        };
        function(&api, &guest).expect("no stop")
    };
    let word = |at: u64| {
        let memory = memory.lock().unwrap();
        u64::from_le_bytes(memory[at as usize..at as usize + 8].try_into().unwrap())
    };
    assert_eq!(call(WebApi2::initialize, &[1, 0x10000]), 1);
    assert_eq!(call(WebApi2::initialize, &[1, 0x10000]), 2);
    assert_eq!(call(WebApi2::terminate, &[2]), 0);
    assert_eq!(call(WebApi2::terminate, &[2]), 0x8055_3404);
    assert_eq!(call(WebApi2::create_user_context, &[0, 7]), 0x8055_3403);
    assert_eq!(call(WebApi2::create_user_context, &[3, 7]), 0x8055_3404);
    assert_eq!(call(WebApi2::create_user_context, &[1, 7]), 0x1_0001);
    assert_eq!(
        call(WebApi2::create_user_context, &[1, 7]),
        0x8055_340a,
        "one a user"
    );
    let user = 0x1_0001;
    let request = [user, TEXT, TEXT, 0, 0, OUT];
    assert_eq!(call(WebApi2::create_request, &request), 0);
    let id = word(OUT);
    assert_eq!(id, 0x1_0001_0000_0001);
    assert_eq!(
        call(WebApi2::create_request, &[user, 0, TEXT, 0, 0, OUT]),
        0x8055_3402
    );
    memory.lock().unwrap()[CONTENT as usize] = 4;
    let typeless = [user, TEXT, TEXT, 0, CONTENT, OUT];
    assert_eq!(
        call(WebApi2::create_request, &typeless),
        0x8055_3408,
        "a length, no type"
    );
    assert_eq!(call(WebApi2::add_header, &[id, TEXT, TEXT]), 0);
    assert_eq!(call(WebApi2::add_header, &[id, 0, TEXT]), 0x8055_3402);
    assert_eq!(
        call(WebApi2::add_header, &[id + 1, TEXT, TEXT]),
        0x8055_3406
    );
    memory.lock().unwrap()[INFO as usize..INFO as usize + 32].fill(0xff);
    assert_eq!(call(WebApi2::send_request, &[id, 0, 0, INFO]), 0x8055_3407);
    assert_eq!(
        (word(INFO) as u32, word(INFO + 24)),
        (0, 0),
        "no status, no data"
    );
    assert_eq!(call(WebApi2::no_response, &[id, OUT, 16]), 0x8055_3406);
    assert_eq!(call(WebApi2::abort_request, &[id]), 0);
    assert_eq!(call(WebApi2::delete_request, &[id]), 0);
    assert_eq!(call(WebApi2::delete_request, &[id]), 0x8055_3406);
    assert_eq!(
        call(WebApi2::create_push_context, &[user, OUT]),
        0x8055_3406
    );
    assert_eq!(call(WebApi2::create_push_context, &[user, 0]), 0x8055_3402);
    assert_eq!(call(WebApi2::start_push_context, &[user, OUT]), 0);
    assert_eq!(call(WebApi2::push_context_done, &[user, OUT]), 0);
    assert_eq!(call(WebApi2::delete_user_context, &[user]), 0);
    assert_eq!(call(WebApi2::delete_user_context, &[user]), 0x8055_3405);
    assert_eq!(call(WebApi2::send_request, &[id, 0, 0, 0]), 0x8055_3405);
}
