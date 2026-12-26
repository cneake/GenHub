// Simple API key obfuscation module for GenHub
// Uses XOR cipher with SHA-256 derived key from machine hostname.
// This is NOT cryptographically secure, but prevents plaintext API keys
// from appearing in the SQLite database file.
//
// Encrypted values are prefixed with "enc:" to distinguish from plaintext.
// Existing plaintext values are transparently migrated on next read/write.

use sha2::{Sha256, Digest};

/// Derive a 32-byte key from machine hostname + app secret.
fn derive_key() -> [u8; 32] {
    let hostname = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "unknown".to_string());
    let username = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "unknown".to_string());
    let seed = format!("{}{}:genhub_v1:{}", hostname, username, hostname.len());
    let mut hasher = Sha256::new();
    hasher.update(seed.as_bytes());
    let result = hasher.finalize();
    let mut key = [0u8; 32];
    key.copy_from_slice(&result);
    key
}

/// Encrypt (obfuscate) a plaintext string.
/// Returns "enc:" + hex-encoded XOR'd bytes.
pub fn encrypt(plaintext: &str) -> String {
    if plaintext.is_empty() {
        return String::new();
    }
    // Already encrypted
    if plaintext.starts_with("enc:") {
        return plaintext.to_string();
    }
    let key = derive_key();
    let bytes = plaintext.as_bytes();
    let encrypted: Vec<u8> = bytes
        .iter()
        .enumerate()
        .map(|(i, &b)| b ^ key[i % key.len()])
        .collect();
    format!("enc:{}", hex::encode(&encrypted))
}

/// Decrypt an encrypted string. Returns plaintext.
/// If the input doesn't start with "enc:", returns it as-is (plaintext migration).
pub fn decrypt(ciphertext: &str) -> String {
    if ciphertext.is_empty() {
        return String::new();
    }
    // Not encrypted (plaintext) - return as-is
    if !ciphertext.starts_with("enc:") {
        return ciphertext.to_string();
    }
    let hex_part = &ciphertext[4..];
    let bytes = match hex::decode(hex_part) {
        Ok(b) => b,
        Err(_) => return ciphertext.to_string(), // Corrupted, return as-is
    };
    let key = derive_key();
    let decrypted: Vec<u8> = bytes
        .iter()
        .enumerate()
        .map(|(i, &b)| b ^ key[i % key.len()])
        .collect();
    String::from_utf8(decrypted).unwrap_or_else(|_| ciphertext.to_string())
}

/// Check if a value is encrypted (starts with "enc:").
#[allow(dead_code)]
pub fn is_encrypted(value: &str) -> bool {
    value.starts_with("enc:")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt() {
        let original = "sk-abc123xyz";
        let encrypted = encrypt(original);
        assert!(encrypted.starts_with("enc:"));
        assert_ne!(encrypted, original);
        let decrypted = decrypt(&encrypted);
        assert_eq!(decrypted, original);
    }

    #[test]
    fn test_plaintext_migration() {
        let plaintext = "sk-legacy-key";
        // Decrypting plaintext should return as-is
        let result = decrypt(plaintext);
        assert_eq!(result, plaintext);
    }

    #[test]
    fn test_empty() {
        assert_eq!(encrypt(""), "");
        assert_eq!(decrypt(""), "");
    }

    #[test]
    fn test_double_encrypt() {
        let original = "sk-test";
        let encrypted = encrypt(original);
        let double = encrypt(&encrypted);
        assert_eq!(double, encrypted); // Should not double-encrypt
    }
}
