//! Opaque random tokens (refresh, invites, password resets). Only their SHA-256 is stored.

use base64::Engine;
use rand::RngCore;
use sha2::{Digest, Sha256};

pub fn random_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// Short human-friendly invite code like `NADA-7K2P-QX9M`.
pub fn invite_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut bytes = [0u8; 8];
    rand::rng().fill_bytes(&mut bytes);
    let chars: String = bytes.iter().map(|b| ALPHABET[(*b as usize) % ALPHABET.len()] as char).collect();
    format!("NADA-{}-{}", &chars[..4], &chars[4..])
}

pub fn sha256_hex(value: &str) -> String {
    hex::encode(Sha256::digest(value.trim().to_uppercase().as_bytes()))
}

pub fn sha256_hex_exact(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}
