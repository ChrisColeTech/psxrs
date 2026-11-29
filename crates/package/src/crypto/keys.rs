//! The two fake-package RSA keysets and the RSAES-PKCS1v15 decrypt they serve. The keyset numbers
//! live one file per keyset (`keys_dk3`, `keys_fake`); nothing here touches a retail keyset. A
//! decrypt whose padding does not hold means the package was not signed for fake keys: it is
//! reported as a retail package, never guessed at (docs/00 §3).

use rsa::pkcs1v15::Pkcs1v15Encrypt;
use rsa::{BigUint, RsaPrivateKey};

use super::keys_dk3;
use super::keys_fake;
use crate::constants::words;
use crate::model::error::{Error, Reason};

/// One RSA-2048 keyset: component arrays in big-endian byte order. The RSA arithmetic derives its
/// CRT parameters from the primes, so the pre-computed CRT components ride along as data only.
pub struct Keyset {
    #[expect(
        dead_code,
        reason = "ported with the keyset; RSA derives CRT from the primes"
    )]
    exponent1: &'static [u8; 128],
    #[expect(
        dead_code,
        reason = "ported with the keyset; RSA derives CRT from the primes"
    )]
    exponent2: &'static [u8; 128],
    public_exponent: &'static [u8; 4],
    #[expect(
        dead_code,
        reason = "ported with the keyset; RSA derives CRT from the primes"
    )]
    coefficient: &'static [u8; 128],
    modulus: &'static [u8; 256],
    prime1: &'static [u8; 128],
    prime2: &'static [u8; 128],
    private_exponent: &'static [u8; 256],
}

/// The keyset that decrypts dk3 out of entry 0x10.
pub const DK3_KEYSET: Keyset = Keyset {
    exponent1: &keys_dk3::EXPONENT1,
    exponent2: &keys_dk3::EXPONENT2,
    public_exponent: &keys_dk3::PUBLIC_EXPONENT,
    coefficient: &keys_dk3::COEFFICIENT,
    modulus: &keys_dk3::MODULUS,
    prime1: &keys_dk3::PRIME1,
    prime2: &keys_dk3::PRIME2,
    private_exponent: &keys_dk3::PRIVATE_EXPONENT,
};

/// The keyset that decrypts the image key into ekpfs.
pub const FAKE_KEYSET: Keyset = Keyset {
    exponent1: &keys_fake::EXPONENT1,
    exponent2: &keys_fake::EXPONENT2,
    public_exponent: &keys_fake::PUBLIC_EXPONENT,
    coefficient: &keys_fake::COEFFICIENT,
    modulus: &keys_fake::MODULUS,
    prime1: &keys_fake::PRIME1,
    prime2: &keys_fake::PRIME2,
    private_exponent: &keys_fake::PRIVATE_EXPONENT,
};

fn big(bytes: &[u8]) -> BigUint {
    BigUint::from_bytes_be(bytes)
}

/// RSAES-PKCS1v15-decrypts `ciphertext` with `keyset` and keeps the first 32 bytes. A padding
/// failure names the package as retail: the fake keysets open fake packages and nothing else.
pub fn decrypt_32(
    keyset: &Keyset,
    ciphertext: &[u8; 256],
    file: &str,
    offset: u64,
    field: &str,
) -> Result<[u8; 32], Error> {
    let key = RsaPrivateKey::from_components(
        big(keyset.modulus),
        big(keyset.public_exponent),
        big(keyset.private_exponent),
        vec![big(keyset.prime1), big(keyset.prime2)],
    )
    .map_err(|_| Error::new(file, 0, words::FIELD_KEYSET, Reason::FieldOutOfRange))?;
    let plain = key
        .decrypt(Pkcs1v15Encrypt, ciphertext)
        .map_err(|_| retail_error(file, offset, field))?;
    if plain.len() < 32 {
        return Err(Error::new(file, offset, field, Reason::Truncated));
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&plain[..32]);
    Ok(out)
}

/// The error a failed fake-key decrypt produces: the package is retail or otherwise not readable
/// with these keys, and the message says which.
pub fn retail_error(file: &str, offset: u64, field: &str) -> Error {
    Error::new(
        file,
        offset,
        field,
        Reason::Unsupported(words::RETAIL_PACKAGE),
    )
}

/// The keyset-level failure never fires with the built-in constants, but if it did the error says
/// the field that broke instead of guessing.
pub fn keyset_error(file: &str, offset: u64, field: &str) -> Error {
    Error::new(file, offset, field, Reason::FieldOutOfRange)
}
