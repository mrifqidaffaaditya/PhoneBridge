use anyhow::Result;
use rand::RngCore;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use crate::crypto::{derive_handshake_keys, derive_session_keys, Crypto};
use crate::input::inject::InputState;
use crate::net::packet::{
    Header, HelloAckPayload, HelloPayload, PacketType, StreamId,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Idle,
    Connecting,
    Connected,
    Reconnecting,
}

/// Computes reconnect delay sequence: 1s, 2s, 4s, then capped at 5s.
pub fn reconnect_backoff(attempt: u32) -> Duration {
    match attempt {
        0 => Duration::from_secs(1),
        1 => Duration::from_secs(2),
        2 => Duration::from_secs(4),
        _ => Duration::from_secs(5),
    }
}

pub struct PendingSession {
    pub session_id: u32,
    pub peer: SocketAddr,
    pub crypto: Crypto,
    pub device_name: String,
    pub created_at: Instant,
}

pub struct ServerSession {
    pairing_key: [u8; 32],
    hs_c2s_key: [u8; 32],
    hs_s2c_key: [u8; 32],
    pub state: SessionState,
    pub active_session_id: Option<u32>,
    pub active_peer: Option<SocketAddr>,
    pub active_crypto: Option<Crypto>,
    pub pending: Option<PendingSession>,
    pub input_state: InputState,
    pub last_activity: Instant,
}

impl ServerSession {
    pub fn new(pairing_key: [u8; 32]) -> Result<Self> {
        let (hs_c2s_key, hs_s2c_key) = derive_handshake_keys(&pairing_key)?;
        Ok(Self {
            pairing_key,
            hs_c2s_key,
            hs_s2c_key,
            state: SessionState::Idle,
            active_session_id: None,
            active_peer: None,
            active_crypto: None,
            pending: None,
            input_state: InputState::default(),
            last_activity: Instant::now(),
        })
    }

    pub fn handle_hello(&mut self, datagram: &[u8], peer: SocketAddr) -> Result<Vec<u8>> {
        let (header, plaintext) = Crypto::open_handshake(&self.hs_c2s_key, datagram)?;
        if header.packet_type != PacketType::Hello {
            anyhow::bail!("expected HELLO packet");
        }
        let hello = HelloPayload::decode(&plaintext)?;
        let mut server_nonce = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut server_nonce);
        let session_id = rand::thread_rng().next_u32().max(1);

        let (c2s_key, s2c_key) =
            derive_session_keys(&self.pairing_key, &hello.client_nonce, &server_nonce)?;

        // Server sends with s2c_key and receives with c2s_key.
        self.pending = Some(PendingSession {
            session_id,
            peer,
            crypto: Crypto::new(s2c_key, c2s_key),
            device_name: hello.device_name,
            created_at: Instant::now(),
        });
        if self.state == SessionState::Idle {
            self.state = SessionState::Connecting;
        }

        let ack_header = Header {
            packet_type: PacketType::HelloAck,
            stream: StreamId::Control,
            flags: 0,
            session: session_id,
            counter: 0,
        };
        let ack_payload = HelloAckPayload {
            server_nonce,
            session_id,
        }
        .encode();
        Crypto::seal_handshake(&self.hs_s2c_key, ack_header, &ack_payload, None)
    }

    /// Opens an encrypted session datagram. Promotes a pending session to active
    /// only after the first valid session-key-encrypted packet arrives.
    pub fn open_packet(&mut self, datagram: &[u8], peer: SocketAddr) -> Result<(Header, Vec<u8>)> {
        if let Some(pending) = self.pending.as_mut() {
            if let Ok((hdr, pt)) = pending.crypto.open(datagram, pending.session_id) {
                let promoted = self.pending.take().unwrap();
                self.input_state.release_all();
                self.active_session_id = Some(promoted.session_id);
                self.active_peer = Some(peer);
                self.active_crypto = Some(promoted.crypto);
                self.state = SessionState::Connected;
                self.last_activity = Instant::now();
                return Ok((hdr, pt));
            }
        }

        let session_id = self
            .active_session_id
            .ok_or_else(|| anyhow::anyhow!("no active session"))?;
        let crypto = self
            .active_crypto
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("missing session crypto"))?;
        let (hdr, pt) = crypto.open(datagram, session_id)?;
        self.active_peer = Some(peer);
        self.last_activity = Instant::now();
        Ok((hdr, pt))
    }

    pub fn transition_disconnected(&mut self, reconnect: bool) {
        if self.state == SessionState::Connected {
            self.input_state.release_all();
        }
        self.state = if reconnect {
            SessionState::Reconnecting
        } else {
            self.active_session_id = None;
            self.active_peer = None;
            self.active_crypto = None;
            SessionState::Idle
        };
    }
}
