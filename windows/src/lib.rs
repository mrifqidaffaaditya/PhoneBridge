pub mod audio;
pub mod config;
pub mod crypto;
pub mod input;
pub mod net;
pub mod pairing;
pub mod session;
pub mod ui;
pub mod video;

pub const DEFAULT_PORT: u16 = 50505;
pub const MAX_DATAGRAM_BYTES: usize = 1200;
pub const SAMPLE_RATE_HZ: u32 = 48_000;
pub const SPEAKER_CHANNELS: usize = 2;
pub const MIC_CHANNELS: usize = 1;
pub const SPEAKER_PACKET_MS: usize = 5;
pub const MIC_PACKET_MS: usize = 10;
pub const SPEAKER_PCM_BYTES: usize = 960;
pub const MIC_PCM_BYTES: usize = 960;
