//! The fake-package key chain (docs/02 section 2.12, steps a–d): entry 0x10 → dk3 through the
//! PkgDerivedKey3 keyset; entry 0x20 → iv key (SHA-256 over the raw entry row and dk3) → the
//! AES-128-CBC image key → ekpfs through the FakeKeyset; the superblock seed → the PFS tweak and
//! data keys. Any RSA failure names the package as retail.

use std::fs::File;

use crate::constants::cnt_ids;
use crate::constants::words;
use crate::crypto;
use crate::crypto::xts::Xts;
use crate::formats::cnt::entry_by_id;
use crate::model::cnt::CntEntry;
use crate::model::error::{Error, Reason};
use crate::services::pkg_io::read_at;

const KEYS_BLOB_DIGESTS: usize = 32 + 7 * 32;
const KEYS_BLOB_SIZE: usize = KEYS_BLOB_DIGESTS + 7 * 256;

/// Derives the XTS context of a package's PFS image from its entries.
pub fn derive_keys(
    handle: &mut File,
    path: &str,
    entries: &[CntEntry],
    pfs_image_offset: u64,
) -> Result<Xts, Error> {
    let dk3 = dk3_key(handle, path, entries)?;
    let ekpfs = ekpfs_key(handle, path, entries, &dk3)?;

    let mut seed = [0u8; 16];
    let seed_pos = pfs_image_offset + crate::constants::pfs::SEED_OFFSET_IN_IMAGE;
    read_at(handle, path, seed_pos, &mut seed, "pfs seed")?;
    let (tweak, data) = crypto::derive::pfs_keys(&ekpfs, &seed, path, seed_pos, "pfs keys")?;
    Ok(Xts::new(&tweak, &data))
}

/// RSA-decrypts key 3 of entry 0x10 with the PkgDerivedKey3 keyset.
fn dk3_key(handle: &mut File, path: &str, entries: &[CntEntry]) -> Result<[u8; 32], Error> {
    let entry = entry_by_id(entries, cnt_ids::ENTRY_ID_KEYS)
        .ok_or_else(|| Error::new(path, 0, words::FIELD_DK3, Reason::NotASource))?;
    let mut blob = vec![0u8; KEYS_BLOB_SIZE];
    read_at(
        handle,
        path,
        entry.offset as u64,
        &mut blob,
        words::FIELD_DK3,
    )?;
    let mut key3 = [0u8; 256];
    key3.copy_from_slice(&blob[KEYS_BLOB_DIGESTS + 3 * 256..KEYS_BLOB_DIGESTS + 4 * 256]);
    crypto::keys::decrypt_32(
        &crypto::keys::DK3_KEYSET,
        &key3,
        path,
        entry.offset as u64,
        words::FIELD_DK3,
    )
}

/// Derives the iv key from the raw entry-0x20 row and dk3, AES-128-CBC-decrypts the image key,
/// then RSA-decrypts it with the FakeKeyset into ekpfs.
fn ekpfs_key(
    handle: &mut File,
    path: &str,
    entries: &[CntEntry],
    dk3: &[u8; 32],
) -> Result<[u8; 32], Error> {
    let entry = entry_by_id(entries, cnt_ids::ENTRY_ID_IMAGE_KEY)
        .ok_or_else(|| Error::new(path, 0, words::FIELD_IMAGE_KEY, Reason::NotASource))?;
    let mut encrypted = [0u8; 256];
    read_at(
        handle,
        path,
        entry.offset as u64,
        &mut encrypted,
        words::FIELD_IMAGE_KEY,
    )?;
    let iv = crypto::derive::iv_key(&entry.raw_row(), dk3);
    let image_key = crypto::derive::image_key(&iv, &encrypted);
    crypto::keys::decrypt_32(
        &crypto::keys::FAKE_KEYSET,
        &image_key,
        path,
        entry.offset as u64,
        words::FIELD_IMAGE_KEY,
    )
}
