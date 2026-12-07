// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Salted Argon2id key derivation and constant time verification for App Password Lock.
//! Plaintext secret buffers are overwritten in volatile RAM using zeroize immediately after use.

use crate::error::AppError;
use argon2::{Algorithm, Argon2, Params, Version};
use password_hash::rand_core::OsRng;
use password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use zeroize::Zeroizing;

/* Enforced for new passwords only; verification ignores length, so older short ones still work */
const MIN_PASSWORD_CHARS: usize = 8;
const MAX_PASSWORD_CHARS: usize = 256;

fn build_argon2id_instance() -> Result<Argon2<'static>, AppError> {
    /* OWASP recommended interactive desktop Argon2id profile: 19 MiB RAM, 2 iterations, 1 lane */
    let params = Params::new(19_456, 2, 1, Some(32))
        .map_err(|err| AppError::Security(format!("Failed to configure Argon2id parameters: {err}")))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

pub fn hash_app_password(raw_password: String) -> Result<String, AppError> {
    let secret = Zeroizing::new(raw_password);
    let char_len = secret.chars().count();
    if char_len < MIN_PASSWORD_CHARS {
        return Err(AppError::Validation(format!(
            "Password must be at least {MIN_PASSWORD_CHARS} characters long"
        )));
    }
    if char_len > MAX_PASSWORD_CHARS {
        return Err(AppError::Validation(format!(
            "Password cannot exceed {MAX_PASSWORD_CHARS} characters"
        )));
    }

    let salt = SaltString::generate(&mut OsRng);
    let argon2 = build_argon2id_instance()?;
    let phc_string = argon2
        .hash_password(secret.as_bytes(), &salt)
        .map_err(|err| AppError::Security(format!("Password key derivation failed: {err}")))?
        .to_string();

    Ok(phc_string)
}

pub fn verify_app_password(raw_password: String, stored_phc_hash: &str) -> Result<bool, AppError> {
    let secret = Zeroizing::new(raw_password);
    if stored_phc_hash.trim().is_empty() {
        return Ok(false);
    }

    let parsed_hash = PasswordHash::new(stored_phc_hash)
        .map_err(|err| AppError::Security(format!("Stored password digest is malformed: {err}")))?;
    let argon2 = build_argon2id_instance()?;

    Ok(argon2
        .verify_password(secret.as_bytes(), &parsed_hash)
        .is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_with_unique_salts_never_stores_plaintext_and_verifies_accurately() {
        let hash_one = hash_app_password("ObsidianVault2026!".to_string()).unwrap();
        let hash_two = hash_app_password("ObsidianVault2026!".to_string()).unwrap();

        assert!(hash_one.starts_with("$argon2id$v=19$"));
        assert_ne!(hash_one, hash_two);
        assert!(!hash_one.contains("ObsidianVault2026!"));

        assert!(verify_app_password("ObsidianVault2026!".to_string(), &hash_one).unwrap());
        assert!(verify_app_password("ObsidianVault2026!".to_string(), &hash_two).unwrap());
        assert!(!verify_app_password("WrongPassword99".to_string(), &hash_one).unwrap());
    }

    #[test]
    fn requires_at_least_eight_characters_for_new_passwords() {
        assert!(hash_app_password("abc".to_string()).is_err());
        assert!(hash_app_password("Seven77".to_string()).is_err());
        /* The limit counts characters, not UTF-8 bytes */
        assert!(hash_app_password("🔒🔒🔒🔒🔒🔒🔒".to_string()).is_err());

        let accepted = hash_app_password("Pässwört".to_string()).unwrap();
        assert!(verify_app_password("Pässwört".to_string(), &accepted).unwrap());
    }

    #[test]
    fn still_verifies_hashes_of_shorter_passwords_set_under_the_old_minimum() {
        let salt = SaltString::generate(&mut OsRng);
        let legacy_hash = build_argon2id_instance()
            .unwrap()
            .hash_password(b"abcd", &salt)
            .unwrap()
            .to_string();

        assert!(verify_app_password("abcd".to_string(), &legacy_hash).unwrap());
        assert!(!verify_app_password("abce".to_string(), &legacy_hash).unwrap());
    }
}
