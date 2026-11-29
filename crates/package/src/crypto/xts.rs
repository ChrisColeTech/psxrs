//! AES-128-XTS decryption over 0x1000-byte sectors, hand-rolled on the `aes` crate. Sector `n`'s
//! tweak is the little-endian u64 sector number in sixteen zero bytes, encrypted with the tweak
//! key; each 16-byte block decrypts under the data key with the tweak XORed in on both sides, and
//! the tweak doubles in GF(2^128) per block (IEEE P1619, 0x87 reduction).

use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit};
use aes::{Aes128, Block};

use crate::constants::pfs;

/// A sector XTS context: two AES-128 keys.
pub struct Xts {
    data: Aes128,
    tweak: Aes128,
}

impl Xts {
    /// Builds the context from the PFS tweak key and data key.
    pub fn new(tweak_key: &[u8; 16], data_key: &[u8; 16]) -> Self {
        Self {
            data: Aes128::new(data_key.into()),
            tweak: Aes128::new(tweak_key.into()),
        }
    }

    /// Decrypts `sectors` whole sectors in place, starting at sector number `first`.
    pub fn decrypt_sectors(&self, sectors: &mut [u8], first: u64) {
        let count = sectors.len() / pfs::XTS_SECTOR_SIZE as usize;
        for index in 0..count {
            let from = index * pfs::XTS_SECTOR_SIZE as usize;
            let to = from + pfs::XTS_SECTOR_SIZE as usize;
            self.decrypt_sector(&mut sectors[from..to], first + index as u64);
        }
    }

    /// Decrypts one whole sector in place.
    pub fn decrypt_sector(&self, sector: &mut [u8], number: u64) {
        let mut tweak = [0u8; 16];
        tweak[0..8].copy_from_slice(&number.to_le_bytes());
        self.tweak.encrypt_block((&mut tweak).into());

        for index in 0..sector.len() / 16 {
            let at = index * 16;
            let block = &mut sector[at..at + 16];
            for (byte, t) in block.iter_mut().zip(&tweak) {
                *byte ^= t;
            }
            self.data.decrypt_block(Block::from_mut_slice(block));
            for (byte, t) in block.iter_mut().zip(&tweak) {
                *byte ^= t;
            }
            gf_double(&mut tweak);
        }
    }
}

/// Doubles the tweak in GF(2^128): bits shift toward the most significant byte, the bit that
/// falls out reduces through 0x87 into byte 0.
pub fn gf_double(tweak: &mut [u8; 16]) {
    let mut carry = 0u8;
    for byte in tweak.iter_mut() {
        let out = (*byte >> 7) & 1;
        *byte = (*byte << 1) | carry;
        carry = out;
    }
    if carry != 0 {
        tweak[0] ^= 0x87;
    }
}
