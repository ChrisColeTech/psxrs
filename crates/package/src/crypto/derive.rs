//! Pure key derivations of the fake-package chain (docs/02 section 2.12): the iv key from an entry
//! row and dk3, the 256-byte image key under AES-128-CBC, and the PFS tweak and data keys from
//! ekpfs and the superblock seed. Byte slices in, byte arrays out; the file context arrives from
//! the caller for error naming.

use aes::Aes128;
use aes::cipher::{BlockDecrypt, KeyInit};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use crate::model::error::{Error, Reason};

/// SHA-256 over the raw 32-byte image-key entry row followed by dk3: the 64-byte input whose
/// digest is the iv key (first 16 bytes iv, last 16 bytes key for the image-key decrypt).
pub fn iv_key(entry_row: &[u8; 32], dk3: &[u8; 32]) -> [u8; 32] {
    let mut sha = Sha256::new();
    sha.update(entry_row);
    sha.update(dk3);
    sha.finalize().into()
}

/// AES-128-CBC decrypts the 256-byte image key: iv = iv key bytes 0..16, key = bytes 16..32.
/// Each plaintext block is the AES decryption of the ciphertext block XOR the previous ciphertext
/// block (the iv for the first).
pub fn image_key(iv: &[u8; 32], encrypted: &[u8; 256]) -> [u8; 256] {
    let mut key = [0u8; 16];
    key.copy_from_slice(&iv[16..32]);
    let cipher = Aes128::new((&key).into());

    let mut previous = [0u8; 16];
    previous.copy_from_slice(&iv[0..16]);

    let mut out = [0u8; 256];
    for (index, block) in out.chunks_exact_mut(16).enumerate() {
        let mut cipher_block = [0u8; 16];
        cipher_block.copy_from_slice(&encrypted[index * 16..index * 16 + 16]);
        let mut state = cipher_block;
        for (byte, prev) in state.iter_mut().zip(&previous) {
            *byte ^= prev;
        }
        cipher.decrypt_block((&mut state).into());
        block.copy_from_slice(&state);
        previous = cipher_block;
    }
    out
}

/// HMAC-SHA256 keyed by ekpfs over the little-endian index one and the 16-byte seed: the first 16
/// digest bytes are the tweak key, the last 16 the data key.
pub fn pfs_keys(
    ekpfs: &[u8; 32],
    seed: &[u8; 16],
    file: &str,
    offset: u64,
    field: &str,
) -> Result<([u8; 16], [u8; 16]), Error> {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(ekpfs)
        .map_err(|_| Error::new(file, offset, field, Reason::FieldOutOfRange))?;
    mac.update(&1u32.to_le_bytes());
    mac.update(seed);
    let digest = mac.finalize().into_bytes();
    let mut tweak = [0u8; 16];
    let mut data = [0u8; 16];
    tweak.copy_from_slice(&digest[0..16]);
    data.copy_from_slice(&digest[16..32]);
    Ok((tweak, data))
}
