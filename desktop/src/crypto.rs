use crate::protocol::{E2EE_FRAME_HEADER_LEN, E2EE_FRAME_MAGIC};
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::{engine::general_purpose::STANDARD as BASE64_STD, Engine as _};
use rand::rngs::OsRng;
use rand::RngCore;
use sha2::{Digest, Sha256};

const E2EE_GCM_TAG_LEN: usize = 16;
const E2EE_MIN_FRAME_LEN: usize = E2EE_FRAME_HEADER_LEN + E2EE_GCM_TAG_LEN; // 33 bytes

/// Generates a fresh 16-byte random nonce encoded as 32 lowercase hex characters.
pub fn generate_e2ee_nonce() -> String {
    let mut bytes = [0u8; 16];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Validates that an `e2ee_nonce` string is a 32-char hex string (16 bytes).
pub fn is_valid_e2ee_nonce(nonce: &str) -> bool {
    nonce.len() == 32 && nonce.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Computes the 32-char lowercase hex Nostr room tag (`SHA-256("senkron-room-v1:" || pair_token)[0..32]`).
pub fn nostr_room_tag(pair_token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"senkron-room-v1:");
    hasher.update(pair_token.as_bytes());
    let digest = hex::encode(hasher.finalize());
    digest[..32].to_string()
}

/// Derives the 32-byte AES-256-GCM key for encrypted Nostr signaling (`SHA-256("senkron-sig-v1:" || pair_token)`).
pub fn nostr_sig_key(pair_token: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"senkron-sig-v1:");
    hasher.update(pair_token.as_bytes());
    hasher.finalize().into()
}

/// Encrypts a JSON Nostr signaling ticket as `base64(nonce12 || AES-256-GCM(key, nonce12, aad=[], pt))`.
pub fn encrypt_nostr_ticket(pair_token: &str, ticket_json: &[u8]) -> Result<String, String> {
    let key = nostr_sig_key(pair_token);
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| format!("Nostr AES anahtar hatası: {e}"))?;
    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ct = cipher
        .encrypt(nonce, ticket_json)
        .map_err(|e| format!("Nostr bilet şifreleme hatası: {e}"))?;
    let mut out = Vec::with_capacity(12 + ct.len());
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ct);
    Ok(BASE64_STD.encode(&out))
}

/// Decrypts a base64-encoded Nostr signaling ticket encrypted with `encrypt_nostr_ticket`.
pub fn decrypt_nostr_ticket(pair_token: &str, content_b64: &str) -> Result<Vec<u8>, String> {
    let raw = BASE64_STD
        .decode(content_b64.trim())
        .map_err(|e| format!("Nostr base64 çözümleme hatası: {e}"))?;
    if raw.len() < 12 + E2EE_GCM_TAG_LEN {
        return Err("Nostr şifreli bilet çok kısa".to_string());
    }
    let key = nostr_sig_key(pair_token);
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| format!("Nostr AES anahtar hatası: {e}"))?;
    let nonce = Nonce::from_slice(&raw[..12]);
    cipher
        .decrypt(nonce, &raw[12..])
        .map_err(|_| "Nostr bilet doğrulama veya şifre çözme hatası".to_string())
}

/// Checks if a binary payload begins with the `SKEN` magic prefix and meets the minimum 33-byte envelope size.
pub fn is_sken_frame(frame: &[u8]) -> bool {
    frame.len() >= E2EE_MIN_FRAME_LEN && &frame[0..4] == E2EE_FRAME_MAGIC
}

/// Per-session AES-256-GCM E2EE state implementing `PROTOCOL.md §11` (`SKEN` envelope + 64-packet replay window).
pub struct E2eeSession {
    cipher: Aes256Gcm,
    tx_role_salt: [u8; 4],
    rx_role_salt: [u8; 4],
    tx_counter: u64,
    max_seen_counter: u64,
    seen_mask: u64,
}

impl E2eeSession {
    /// Derives session key and disjoint TX/RX role salts from `pair_token` and local/remote `e2ee_nonce` hex strings.
    pub fn derive(pair_token: &str, local_nonce: &str, remote_nonce: &str) -> Result<Self, String> {
        if pair_token.is_empty() {
            return Err("E2EE için pair_token boş olamaz".to_string());
        }
        if !is_valid_e2ee_nonce(local_nonce) || !is_valid_e2ee_nonce(remote_nonce) {
            return Err("Geçersiz e2ee_nonce (32 hex karakter bekleniyor)".to_string());
        }
        let n_local = local_nonce.to_ascii_lowercase();
        let n_remote = remote_nonce.to_ascii_lowercase();
        if n_local == n_remote {
            return Err("Yerel ve uzak e2ee_nonce aynı olamaz".to_string());
        }

        let (n_min, n_max, tx_role_salt, rx_role_salt) = if n_local < n_remote {
            (
                n_local.as_str(),
                n_remote.as_str(),
                [0x00, 0x00, 0x00, 0x01],
                [0x00, 0x00, 0x00, 0x02],
            )
        } else {
            (
                n_remote.as_str(),
                n_local.as_str(),
                [0x00, 0x00, 0x00, 0x02],
                [0x00, 0x00, 0x00, 0x01],
            )
        };

        let mut hasher = Sha256::new();
        hasher.update(b"senkron-e2ee-v1:");
        hasher.update(pair_token.as_bytes());
        hasher.update(b":");
        hasher.update(n_min.as_bytes());
        hasher.update(b":");
        hasher.update(n_max.as_bytes());
        let key: [u8; 32] = hasher.finalize().into();

        let cipher = Aes256Gcm::new_from_slice(&key)
            .map_err(|e| format!("AES-256-GCM başlatma hatası: {e}"))?;

        Ok(Self {
            cipher,
            tx_role_salt,
            rx_role_salt,
            tx_counter: 0,
            max_seen_counter: 0,
            seen_mask: 0,
        })
    }

    /// Encrypts `plaintext` into a `SKEN` frame with the 17-byte header bound as AAD.
    pub fn encrypt_frame(&mut self, inner_type: u8, plaintext: &[u8]) -> Result<Vec<u8>, String> {
        self.tx_counter = self
            .tx_counter
            .checked_add(1)
            .ok_or_else(|| "E2EE gönderim sayacı taşması".to_string())?;

        let mut header = [0u8; E2EE_FRAME_HEADER_LEN];
        header[0..4].copy_from_slice(E2EE_FRAME_MAGIC);
        header[4] = inner_type;
        header[5..9].copy_from_slice(&self.tx_role_salt);
        header[9..17].copy_from_slice(&self.tx_counter.to_be_bytes());

        let nonce = Nonce::from_slice(&header[5..17]);
        let ct = self
            .cipher
            .encrypt(
                nonce,
                Payload {
                    msg: plaintext,
                    aad: &header,
                },
            )
            .map_err(|e| format!("SKEN şifreleme hatası: {e}"))?;

        let mut out = Vec::with_capacity(E2EE_FRAME_HEADER_LEN + ct.len());
        out.extend_from_slice(&header);
        out.extend_from_slice(&ct);
        Ok(out)
    }

    /// Decrypts and verifies a `SKEN` frame, enforcing 17B AAD, peer role salt, and a 64-packet replay window.
    pub fn decrypt_frame(&mut self, frame: &[u8]) -> Result<(u8, Vec<u8>), String> {
        if frame.len() < E2EE_MIN_FRAME_LEN || &frame[0..4] != E2EE_FRAME_MAGIC {
            return Err("Geçersiz SKEN zarfı".to_string());
        }
        let inner_type = frame[4];
        let header = &frame[0..E2EE_FRAME_HEADER_LEN];
        let role_salt = &frame[5..9];
        if role_salt != self.rx_role_salt {
            return Err("Geçersiz SKEN rol tuzu (yansıma veya eşleşmeme)".to_string());
        }
        let mut cnt_bytes = [0u8; 8];
        cnt_bytes.copy_from_slice(&frame[9..17]);
        let counter = u64::from_be_bytes(cnt_bytes);
        if counter == 0 {
            return Err("Geçersiz SKEN sayaç değeri (0)".to_string());
        }

        // Check replay window BEFORE decrypt, commit ONLY AFTER GCM auth tag succeeds
        if counter <= self.max_seen_counter {
            let diff = self.max_seen_counter - counter;
            if diff >= 64 {
                return Err("SKEN yeniden oynatma penceresi dışında (eski sayaç)".to_string());
            }
            if (self.seen_mask & (1u64 << diff)) != 0 {
                return Err("SKEN yinelenen sayaç reddedildi (replay)".to_string());
            }
        }

        let nonce = Nonce::from_slice(&frame[5..17]);
        let plaintext = self
            .cipher
            .decrypt(
                nonce,
                Payload {
                    msg: &frame[E2EE_FRAME_HEADER_LEN..],
                    aad: header,
                },
            )
            .map_err(|_| "SKEN kimlik doğrulama / şifre çözme hatası".to_string())?;

        // Authenticated: advance sliding replay window
        if counter > self.max_seen_counter {
            let shift = counter - self.max_seen_counter;
            if shift >= 64 {
                self.seen_mask = 1;
            } else {
                self.seen_mask = (self.seen_mask << shift) | 1;
            }
            self.max_seen_counter = counter;
        } else {
            let diff = self.max_seen_counter - counter;
            self.seen_mask |= 1u64 << diff;
        }

        Ok((inner_type, plaintext))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{E2EE_INNER_JSON, E2EE_INNER_SKAU, E2EE_INNER_SKSC};

    #[test]
    fn sken_roundtrip_tamper_and_replay_window() {
        let token = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let n_a = "00000000000000000000000000000001";
        let n_b = "ffffffffffffffffffffffffffffffff";

        let mut alice = E2eeSession::derive(token, n_a, n_b).expect("alice derive");
        let mut bob = E2eeSession::derive(token, n_b, n_a).expect("bob derive");

        // Roundtrip encrypt/decrypt
        let f1 = alice
            .encrypt_frame(E2EE_INNER_JSON, br#"{"type":"ping","ts":1}"#)
            .expect("enc 1");
        let f2 = alice.encrypt_frame(E2EE_INNER_SKAU, b"audio-pkt").expect("enc 2");
        let f3 = alice.encrypt_frame(E2EE_INNER_SKSC, b"video-pkt").expect("enc 3");

        // Out-of-order delivery within 64-packet window must succeed
        let (t3, p3) = bob.decrypt_frame(&f3).expect("dec f3 first");
        assert_eq!(t3, E2EE_INNER_SKSC);
        assert_eq!(p3, b"video-pkt");

        // Tampered ciphertext / header must fail without poisoning replay window for f1
        let mut tampered = f1.clone();
        tampered[20] ^= 0xFF;
        assert!(bob.decrypt_frame(&tampered).is_err());

        let mut aad_tampered = f1.clone();
        aad_tampered[4] = E2EE_INNER_SKAU;
        assert!(bob.decrypt_frame(&aad_tampered).is_err());

        // Original f1 still decrypts after tampered attempt
        let (t1, p1) = bob.decrypt_frame(&f1).expect("dec f1");
        assert_eq!(t1, E2EE_INNER_JSON);
        assert_eq!(p1, br#"{"type":"ping","ts":1}"#);

        // Replay of f1 or f3 must fail
        assert!(bob.decrypt_frame(&f1).is_err());
        assert!(bob.decrypt_frame(&f3).is_err());

        // Self-reflection must fail (disjoint role salts)
        assert!(alice.decrypt_frame(&f2).is_err());

        // Out-of-window stale packet (> 64 behind) must fail
        for _ in 0..65 {
            let fx = alice.encrypt_frame(E2EE_INNER_JSON, b"{}").unwrap();
            bob.decrypt_frame(&fx).unwrap();
        }
        assert!(bob.decrypt_frame(&f2).is_err());
    }

    #[test]
    fn nostr_ticket_encrypt_decrypt_and_room_tag() {
        let token = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";
        let tag = nostr_room_tag(token);
        assert_eq!(tag.len(), 32);
        assert!(tag.chars().all(|c| c.is_ascii_hexdigit()));

        let payload = br#"{"v":1,"from":"pc-1","role":"answer","pub_ip":"1.2.3.4","pub_port":45000}"#;
        let enc = encrypt_nostr_ticket(token, payload).expect("encrypt");
        let dec = decrypt_nostr_ticket(token, &enc).expect("decrypt");
        assert_eq!(dec, payload);

        let wrong_token = "0000000000000000000000000000000000000000000000000000000000000000";
        assert!(decrypt_nostr_ticket(wrong_token, &enc).is_err());
    }
}
