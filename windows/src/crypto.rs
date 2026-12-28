use anyhow::{anyhow, bail, Result};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use hkdf::Hkdf;
use rand::RngCore;
use sha2::Sha256;

use crate::net::packet::{Header, HANDSHAKE_NONCE_LEN, HEADER_LEN, MAX_DATAGRAM, TAG_LEN};

pub const INFO_HANDSHAKE_C2S: &[u8] = b"phonebridge-v1-handshake-c2s";
pub const INFO_HANDSHAKE_S2C: &[u8] = b"phonebridge-v1-handshake-s2c";
pub const INFO_SESSION_C2S: &[u8] = b"phonebridge-v1-session-c2s";
pub const INFO_SESSION_S2C: &[u8] = b"phonebridge-v1-session-s2c";

pub fn hkdf_sha256_32(ikm: &[u8], salt: &[u8], info: &[u8]) -> Result<[u8; 32]> {
    let hk = Hkdf::<Sha256>::new(if salt.is_empty() { None } else { Some(salt) }, ikm);
    let mut okm = [0u8; 32];
    hk.expand(info, &mut okm)
        .map_err(|_| anyhow!("HKDF expand failed"))?;
    Ok(okm)
}

pub fn derive_handshake_keys(pairing_key: &[u8; 32]) -> Result<([u8; 32], [u8; 32])> {
    let c2s = hkdf_sha256_32(pairing_key, &[], INFO_HANDSHAKE_C2S)?;
    let s2c = hkdf_sha256_32(pairing_key, &[], INFO_HANDSHAKE_S2C)?;
    Ok((c2s, s2c))
}

pub fn derive_session_keys(
    pairing_key: &[u8; 32],
    client_nonce: &[u8; 16],
    server_nonce: &[u8; 16],
) -> Result<([u8; 32], [u8; 32])> {
    let mut salt = [0u8; 32];
    salt[..16].copy_from_slice(client_nonce);
    salt[16..].copy_from_slice(server_nonce);
    let c2s = hkdf_sha256_32(pairing_key, &salt, INFO_SESSION_C2S)?;
    let s2c = hkdf_sha256_32(pairing_key, &salt, INFO_SESSION_S2C)?;
    Ok((c2s, s2c))
}

pub fn session_nonce(counter: u64) -> [u8; 12] {
    let mut nonce = [0u8; 12];
    nonce[4..12].copy_from_slice(&counter.to_be_bytes());
    nonce
}

pub fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

pub fn hex_decode_32(hex: &str) -> Result<[u8; 32]> {
    let trimmed = hex.trim();
    if trimmed.len() != 64 {
        bail!("expected 64 hex chars for 32-byte key, got {}", trimmed.len());
    }
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&trimmed[i * 2..i * 2 + 2], 16)?;
    }
    Ok(out)
}

#[derive(Debug, Default, Clone)]
pub struct ReplayWindow {
    initialized: bool,
    highest: u64,
    bitmap: u64,
}

impl ReplayWindow {
    pub fn check(&self, counter: u64) -> bool {
        if !self.initialized {
            return true;
        }
        if counter > self.highest {
            return true;
        }
        let diff = self.highest - counter;
        if diff >= 64 {
            return false;
        }
        (self.bitmap & (1u64 << diff)) == 0
    }

    pub fn accept(&mut self, counter: u64) {
        if !self.initialized {
            self.initialized = true;
            self.highest = counter;
            self.bitmap = 1;
            return;
        }
        if counter > self.highest {
            let shift = counter - self.highest;
            self.bitmap = if shift >= 64 {
                1
            } else {
                (self.bitmap << shift) | 1
            };
            self.highest = counter;
        } else {
            let diff = self.highest - counter;
            if diff < 64 {
                self.bitmap |= 1u64 << diff;
            }
        }
    }
}

pub struct Crypto {
    send_key: [u8; 32],
    recv_key: [u8; 32],
    send_counter: u64,
    replay: ReplayWindow,
}

impl Crypto {
    pub fn new(send_key: [u8; 32], recv_key: [u8; 32]) -> Self {
        Self {
            send_key,
            recv_key,
            send_counter: 0,
            replay: ReplayWindow::default(),
        }
    }

    pub fn next_counter(&mut self) -> u64 {
        self.send_counter = self.send_counter.wrapping_add(1);
        self.send_counter
    }

    pub fn seal(&mut self, mut header: Header, plaintext: &[u8]) -> Result<Vec<u8>> {
        let counter = self.next_counter();
        header.counter = counter;
        let header_bytes = header.encode();
        let nonce_bytes = session_nonce(counter);
        let cipher = ChaCha20Poly1305::new((&self.send_key).into());
        let ct_tag = cipher
            .encrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload {
                    msg: plaintext,
                    aad: &header_bytes,
                },
            )
            .map_err(|_| anyhow!("AEAD encryption failed"))?;

        let total = HEADER_LEN + ct_tag.len();
        if total > MAX_DATAGRAM {
            bail!("sealed packet exceeds max datagram: {total}");
        }
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(&header_bytes);
        out.extend_from_slice(&ct_tag);
        Ok(out)
    }

    pub fn open(&mut self, datagram: &[u8], expected_session: u32) -> Result<(Header, Vec<u8>)> {
        if datagram.len() < HEADER_LEN + TAG_LEN {
            bail!("encrypted datagram too short");
        }
        let header_bytes = &datagram[..HEADER_LEN];
        let header = Header::decode(header_bytes)?;
        if header.session != expected_session {
            bail!("session mismatch: got {}, expected {}", header.session, expected_session);
        }
        if !self.replay.check(header.counter) {
            bail!("replayed or stale counter: {}", header.counter);
        }
        let nonce_bytes = session_nonce(header.counter);
        let cipher = ChaCha20Poly1305::new((&self.recv_key).into());
        let plaintext = cipher
            .decrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload {
                    msg: &datagram[HEADER_LEN..],
                    aad: header_bytes,
                },
            )
            .map_err(|_| anyhow!("AEAD authentication failed"))?;
        self.replay.accept(header.counter);
        Ok((header, plaintext))
    }

    pub fn seal_handshake(key: &[u8; 32], header: Header, plaintext: &[u8], nonce_override: Option<[u8; 12]>) -> Result<Vec<u8>> {
        let mut nonce_bytes = [0u8; HANDSHAKE_NONCE_LEN];
        if let Some(n) = nonce_override {
            nonce_bytes = n;
        } else {
            rand::thread_rng().fill_bytes(&mut nonce_bytes);
        }
        let header_bytes = header.encode();
        let cipher = ChaCha20Poly1305::new(key.into());
        let ct_tag = cipher
            .encrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload {
                    msg: plaintext,
                    aad: &header_bytes,
                },
            )
            .map_err(|_| anyhow!("handshake AEAD seal failed"))?;
        let mut out = Vec::with_capacity(HEADER_LEN + HANDSHAKE_NONCE_LEN + ct_tag.len());
        out.extend_from_slice(&header_bytes);
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&ct_tag);
        Ok(out)
    }

    pub fn open_handshake(key: &[u8; 32], datagram: &[u8]) -> Result<(Header, Vec<u8>)> {
        if datagram.len() < HEADER_LEN + HANDSHAKE_NONCE_LEN + TAG_LEN {
            bail!("handshake datagram too short");
        }
        let header_bytes = &datagram[..HEADER_LEN];
        let header = Header::decode(header_bytes)?;
        let nonce_bytes = &datagram[HEADER_LEN..HEADER_LEN + HANDSHAKE_NONCE_LEN];
        let ct_tag = &datagram[HEADER_LEN + HANDSHAKE_NONCE_LEN..];
        let cipher = ChaCha20Poly1305::new(key.into());
        let plaintext = cipher
            .decrypt(
                Nonce::from_slice(nonce_bytes),
                Payload {
                    msg: ct_tag,
                    aad: header_bytes,
                },
            )
            .map_err(|_| anyhow!("handshake AEAD open failed"))?;
        Ok((header, plaintext))
    }
}
