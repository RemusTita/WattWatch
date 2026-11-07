// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Password rules and Argon2id hashing with the `argon2` crate defaults
//! (m = 19 MiB, t = 2, p = 1, the OWASP Password Storage Cheat Sheet minimum).
//! Usage follows the crate documentation: <https://docs.rs/argon2>.

use std::sync::LazyLock;

use argon2::password_hash::SaltString;
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use rand::RngCore;

pub const MIN_LEN: usize = 12;
pub const MAX_LEN: usize = 128;

/// Checks the length rule (counted in characters, not bytes).
pub fn validate(password: &str) -> Result<(), String> {
    let len = password.chars().count();
    if len < MIN_LEN {
        Err(format!("Password must be at least {MIN_LEN} characters"))
    } else if len > MAX_LEN {
        Err(format!("Password must be at most {MAX_LEN} characters"))
    } else {
        Ok(())
    }
}

/// Hashes with a fresh random salt and returns a PHC string (`$argon2id$...`).
pub fn hash(password: &str) -> Result<String, argon2::password_hash::Error> {
    let mut salt_bytes = [0u8; 16];
    rand::rng().fill_bytes(&mut salt_bytes);
    let salt = SaltString::encode_b64(&salt_bytes)?;
    Ok(Argon2::default()
        .hash_password(password.as_bytes(), &salt)?
        .to_string())
}

pub fn verify(password: &str, phc: &str) -> bool {
    PasswordHash::new(phc)
        .map(|parsed| {
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok()
        })
        .unwrap_or(false)
}

/// A hash to verify against when the username does not exist, so a wrong
/// username takes as long as a wrong password.
static DUMMY_HASH: LazyLock<String> =
    LazyLock::new(|| hash("dummy password for timing").expect("argon2 hashing works"));

/// Hashing is CPU-heavy, so it runs off the async worker threads.
pub async fn hash_async(password: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || hash(&password).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

/// Verifies against `phc`, or against a dummy hash when there is no user.
pub async fn verify_async(password: String, phc: Option<String>) -> bool {
    tokio::task::spawn_blocking(move || match phc {
        Some(phc) => verify(&password, &phc),
        None => {
            let _ = verify(&password, &DUMMY_HASH);
            false
        }
    })
    .await
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_rule() {
        assert!(validate("short").is_err());
        assert!(validate("exactly12chr").is_ok());
        assert!(validate(&"x".repeat(128)).is_ok());
        assert!(validate(&"x".repeat(129)).is_err());
        // Twelve characters, more than twelve bytes.
        assert!(validate("ééééééééééé").is_err());
        assert!(validate("éééééééééééé").is_ok());
    }

    #[test]
    fn hash_and_verify() {
        let h = hash("correct horse battery").unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(verify("correct horse battery", &h));
        assert!(!verify("wrong horse battery", &h));
        assert!(!verify("anything", "not a phc string"));
    }

    #[test]
    fn same_password_gets_a_different_salt() {
        assert_ne!(
            hash("same password!").unwrap(),
            hash("same password!").unwrap()
        );
    }
}
