//! Random secrets and their hashes.

use crate::Refusal;
use argon2::Argon2;
use argon2::password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash};
use sha2::{Digest, Sha256};

/// Letters and digits that nobody confuses when copying them by hand.
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub(crate) fn random<const N: usize>() -> Result<[u8; N], Refusal> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|e| Refusal::Internal(e.to_string()))?;
    Ok(bytes)
}

/// Twenty characters, i.e. 100 random bits.
pub(crate) fn random_text() -> Result<String, Refusal> {
    Ok(random::<20>()?
        .iter()
        .map(|b| char::from(ALPHABET[usize::from(b % 32)]))
        .collect())
}

/// A code as it was given, whatever the case, spaces and hyphens it is typed with.
pub(crate) fn read_code(typed: &str) -> String {
    typed
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// In groups of five, as people copy it.
pub(crate) fn in_groups(text: &str) -> String {
    let groups: Vec<&str> = (0..text.len())
        .step_by(5)
        .map(|i| &text[i..text.len().min(i + 5)])
        .collect();
    groups.join("-")
}

pub(crate) fn sha256(text: &str) -> [u8; 32] {
    Sha256::digest(text.as_bytes()).into()
}

pub(crate) fn hash_password(password: &str) -> Result<String, Refusal> {
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| Refusal::Internal(e.to_string()))
}

pub(crate) fn password_matches(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|h| {
        Argon2::default()
            .verify_password(password.as_bytes(), &h)
            .is_ok()
    })
}
