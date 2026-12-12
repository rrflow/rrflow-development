//! A password as the engine keeps it: never the password, only a verifier
//! derived from it with PBKDF2 over HMAC-SHA-256. A client derives the
//! verifier and sends that; the password itself is sent only to sign in, in
//! the `Authorization` header, never in a request body.

use crate::*;
use hmac::{Hmac, KeyInit, Mac};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The fewest PBKDF2 iterations a verifier may use.
pub const MIN_PASSWORD_ITERATIONS: u32 = 600_000;
/// The most, so that checking a password cannot be made to take minutes.
pub const MAX_PASSWORD_ITERATIONS: u32 = 10_000_000;
pub const MIN_PASSWORD_BYTES: usize = 12;
pub const MAX_PASSWORD_BYTES: usize = 1_024;
pub const MIN_PASSWORD_SALT_BYTES: usize = 16;
pub const MAX_PASSWORD_SALT_BYTES: usize = 64;
const PASSWORD_HASH_BYTES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PasswordAlgorithm {
    Pbkdf2HmacSha256,
}

/// What is stored for a password: enough to check a guess, not to recover it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PasswordVerifier {
    pub algorithm: PasswordAlgorithm,
    pub iterations: u32,
    /// Random bytes, as lowercase hexadecimal.
    pub salt: String,
    /// The derived key, as lowercase hexadecimal.
    pub hash: String,
}

impl std::fmt::Debug for PasswordVerifier {
    /// Never prints the salt or the derived key.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PasswordVerifier")
            .field("algorithm", &self.algorithm)
            .field("iterations", &self.iterations)
            .field("salt", &"<redacted>")
            .field("hash", &"<redacted>")
            .finish()
    }
}

impl PasswordVerifier {
    /// Derives the verifier for `password` with a caller-supplied random
    /// `salt`. Refuses a password or salt outside the stated bounds and an
    /// iteration count below the minimum.
    pub fn derive(password: &str, salt: &[u8], iterations: u32) -> Result<Self> {
        validate_password(password)?;
        let verifier = Self {
            algorithm: PasswordAlgorithm::Pbkdf2HmacSha256,
            iterations,
            salt: hex(salt),
            hash: hex(&pbkdf2_hmac_sha256(password.as_bytes(), salt, iterations)?),
        };
        verifier.validate()?;
        Ok(verifier)
    }

    pub fn validate(&self) -> Result<()> {
        let salt_bytes = self.salt.len() / 2;
        if !(MIN_PASSWORD_ITERATIONS..=MAX_PASSWORD_ITERATIONS).contains(&self.iterations)
            || !is_lower_hex(&self.salt)
            || !(MIN_PASSWORD_SALT_BYTES..=MAX_PASSWORD_SALT_BYTES).contains(&salt_bytes)
            || !is_lower_hex(&self.hash)
            || self.hash.len() != PASSWORD_HASH_BYTES * 2
        {
            return invalid(
                "a password verifier uses 600000 to 10000000 iterations, a 16 to 64 byte salt and a 32 byte key, in lowercase hexadecimal",
            );
        }
        Ok(())
    }

    /// Whether `password` is the one this verifier was derived from. The
    /// comparison takes the same time whichever byte differs.
    pub fn verifies(&self, password: &str) -> bool {
        let Some(salt) = unhex(&self.salt) else {
            return false;
        };
        let Ok(derived) = pbkdf2_hmac_sha256(password.as_bytes(), &salt, self.iterations) else {
            return false;
        };
        let derived = hex(&derived);
        derived.len() == self.hash.len()
            && derived
                .bytes()
                .zip(self.hash.bytes())
                .fold(0_u8, |difference, (left, right)| {
                    difference | (left ^ right)
                })
                == 0
    }
}

/// A password a person may choose: 12 to 1024 bytes of text.
pub fn validate_password(password: &str) -> Result<()> {
    if !(MIN_PASSWORD_BYTES..=MAX_PASSWORD_BYTES).contains(&password.len()) {
        return invalid("a password is 12 to 1024 bytes long");
    }
    Ok(())
}

/// PBKDF2 (RFC 8018) with HMAC-SHA-256, for one 32-byte block.
fn pbkdf2_hmac_sha256(password: &[u8], salt: &[u8], iterations: u32) -> Result<[u8; 32]> {
    if iterations == 0 {
        return invalid("PBKDF2 needs at least one iteration");
    }
    let keyed = <Hmac<Sha256Hasher> as KeyInit>::new_from_slice(password)
        .map_err(|error| ContractError(error.to_string()))?;
    let mut first = keyed.clone();
    first.update(salt);
    first.update(&1_u32.to_be_bytes());
    let mut block: [u8; 32] = first.finalize().into_bytes().into();
    let mut derived = block;
    for _ in 1..iterations {
        let mut next = keyed.clone();
        next.update(&block);
        block = next.finalize().into_bytes().into();
        for (accumulated, byte) in derived.iter_mut().zip(block) {
            *accumulated ^= byte;
        }
    }
    Ok(derived)
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut text, "{byte:02x}").expect("writing to String cannot fail");
    }
    text
}

fn is_lower_hex(text: &str) -> bool {
    text.len().is_multiple_of(2)
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !is_lower_hex(text) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The published PBKDF2-HMAC-SHA-256 vectors for "password" and "salt".
    #[test]
    fn the_derivation_matches_the_published_vectors() {
        for (iterations, expected) in [
            (
                1,
                "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b",
            ),
            (
                2,
                "ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43",
            ),
            (
                4096,
                "c5e478d59288c841aa530db6845c4c8d962893a001ce4e11a4963873aa98134a",
            ),
        ] {
            assert_eq!(
                hex(&pbkdf2_hmac_sha256(b"password", b"salt", iterations).unwrap()),
                expected,
                "{iterations} iterations"
            );
        }
    }

    #[test]
    fn a_verifier_checks_its_own_password_and_no_other() {
        let salt = [7_u8; 16];
        let verifier =
            PasswordVerifier::derive("correct horse battery", &salt, MIN_PASSWORD_ITERATIONS)
                .unwrap();
        assert!(verifier.verifies("correct horse battery"));
        assert!(!verifier.verifies("correct horse batterz"));
        assert!(!verifier.verifies(""));
        let printed = format!("{verifier:?}");
        assert!(!printed.contains(&verifier.hash) && !printed.contains(&verifier.salt));
    }

    #[test]
    fn weak_inputs_are_refused() {
        let salt = [7_u8; 16];
        assert!(PasswordVerifier::derive("short", &salt, MIN_PASSWORD_ITERATIONS).is_err());
        assert!(PasswordVerifier::derive(
            "long enough password",
            &salt[..8],
            MIN_PASSWORD_ITERATIONS
        )
        .is_err());
        assert!(PasswordVerifier::derive("long enough password", &salt, 1_000).is_err());
        let mut tampered =
            PasswordVerifier::derive("long enough password", &salt, MIN_PASSWORD_ITERATIONS)
                .unwrap();
        tampered.hash.push_str("00");
        assert!(tampered.validate().is_err());
    }
}
