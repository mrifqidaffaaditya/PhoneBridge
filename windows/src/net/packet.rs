use anyhow::{bail, Result};

pub const MAGIC: [u8; 2] = *b"PB";
pub const VERSION: u8 = 1;
pub const HEADER_LEN: usize = 20;
pub const TAG_LEN: usize = 16;
pub const HANDSHAKE_NONCE_LEN: usize = 12;
pub const MAX_DATAGRAM: usize = 1200;
pub const MAX_DEVICE_NAME_LEN: usize = 64;
pub const MAX_VIDEO_CHUNK_LEN: usize = MAX_DATAGRAM - HEADER_LEN - 8 - TAG_LEN; // 1156

pub const FLAG_KEYFRAME: u8 = 0x01;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PacketType {
    Hello = 1,
    HelloAck = 2,
    Audio = 3,
    Video = 4,
    Input = 5,
    Ack = 6,
    Control = 7,
    Ping = 8,
    Pong = 9,
    Stop = 10,
}

impl PacketType {
    pub fn from_u8(v: u8) -> Result<Self> {
        match v {
            1 => Ok(Self::Hello),
            2 => Ok(Self::HelloAck),
            3 => Ok(Self::Audio),
            4 => Ok(Self::Video),
            5 => Ok(Self::Input),
            6 => Ok(Self::Ack),
            7 => Ok(Self::Control),
            8 => Ok(Self::Ping),
            9 => Ok(Self::Pong),
            10 => Ok(Self::Stop),
            _ => bail!("unknown packet type: {v}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum StreamId {
    Control = 0,
    Speaker = 1,
    Mic = 2,
    Video = 3,
    Input = 4,
}

impl StreamId {
    pub fn from_u8(v: u8) -> Result<Self> {
        match v {
            0 => Ok(Self::Control),
            1 => Ok(Self::Speaker),
            2 => Ok(Self::Mic),
            3 => Ok(Self::Video),
            4 => Ok(Self::Input),
            _ => bail!("unknown stream id: {v}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub packet_type: PacketType,
    pub stream: StreamId,
    pub flags: u8,
    pub session: u32,
    pub counter: u64,
}

impl Header {
    pub fn encode(&self) -> [u8; HEADER_LEN] {
        let mut buf = [0u8; HEADER_LEN];
        buf[0..2].copy_from_slice(&MAGIC);
        buf[2] = VERSION;
        buf[3] = self.packet_type as u8;
        buf[4] = self.stream as u8;
        buf[5] = self.flags;
        // buf[6..8] reserved = 0
        buf[8..12].copy_from_slice(&self.session.to_be_bytes());
        buf[12..20].copy_from_slice(&self.counter.to_be_bytes());
        buf
    }

    pub fn decode(data: &[u8]) -> Result<Self> {
        if data.len() < HEADER_LEN {
            bail!("header too short: {} bytes", data.len());
        }
        if data[0..2] != MAGIC {
            bail!("invalid magic bytes");
        }
        if data[2] != VERSION {
            bail!("unsupported protocol version: {}", data[2]);
        }
        if data[6] != 0 || data[7] != 0 {
            bail!("reserved bytes must be zero");
        }
        let packet_type = PacketType::from_u8(data[3])?;
        let stream = StreamId::from_u8(data[4])?;
        let flags = data[5];
        let session = u32::from_be_bytes(data[8..12].try_into()?);
        let counter = u64::from_be_bytes(data[12..20].try_into()?);
        Ok(Self {
            packet_type,
            stream,
            flags,
            session,
            counter,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    pub header: Header,
    pub payload: Vec<u8>,
}

impl Packet {
    pub fn encode(&self) -> Result<Vec<u8>> {
        let total = HEADER_LEN + self.payload.len();
        if total > MAX_DATAGRAM {
            bail!("packet exceeds max datagram size: {total} > {MAX_DATAGRAM}");
        }
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(&self.header.encode());
        out.extend_from_slice(&self.payload);
        Ok(out)
    }

    pub fn decode(data: &[u8]) -> Result<Self> {
        if data.len() > MAX_DATAGRAM {
            bail!("datagram exceeds max size: {}", data.len());
        }
        let header = Header::decode(data)?;
        let payload = data[HEADER_LEN..].to_vec();
        Ok(Self { header, payload })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelloPayload {
    pub client_nonce: [u8; 16],
    pub device_name: String,
}

impl HelloPayload {
    pub fn encode(&self) -> Result<Vec<u8>> {
        let name = self.device_name.as_bytes();
        if name.len() > MAX_DEVICE_NAME_LEN {
            bail!("device name too long: {}", name.len());
        }
        let mut out = Vec::with_capacity(17 + name.len());
        out.extend_from_slice(&self.client_nonce);
        out.push(name.len() as u8);
        out.extend_from_slice(name);
        Ok(out)
    }

    pub fn decode(data: &[u8]) -> Result<Self> {
        if data.len() < 17 {
            bail!("HELLO payload too short");
        }
        let mut client_nonce = [0u8; 16];
        client_nonce.copy_from_slice(&data[0..16]);
        let name_len = data[16] as usize;
        if name_len > MAX_DEVICE_NAME_LEN || data.len() != 17 + name_len {
            bail!("invalid HELLO device name length: {name_len}");
        }
        let device_name = String::from_utf8(data[17..].to_vec())?;
        Ok(Self {
            client_nonce,
            device_name,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelloAckPayload {
    pub server_nonce: [u8; 16],
    pub session_id: u32,
}

impl HelloAckPayload {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(20);
        out.extend_from_slice(&self.server_nonce);
        out.extend_from_slice(&self.session_id.to_be_bytes());
        out
    }

    pub fn decode(data: &[u8]) -> Result<Self> {
        if data.len() != 20 {
            bail!("HELLO_ACK payload must be 20 bytes, got {}", data.len());
        }
        let mut server_nonce = [0u8; 16];
        server_nonce.copy_from_slice(&data[0..16]);
        let session_id = u32::from_be_bytes(data[16..20].try_into()?);
        Ok(Self {
            server_nonce,
            session_id,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioPayload {
    pub seq: u32,
    pub sample_pos: u32,
    pub pcm_s16le: Vec<u8>,
}

impl AudioPayload {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + self.pcm_s16le.len());
        out.extend_from_slice(&self.seq.to_be_bytes());
        out.extend_from_slice(&self.sample_pos.to_be_bytes());
        out.extend_from_slice(&self.pcm_s16le);
        out
    }

    pub fn decode(data: &[u8]) -> Result<Self> {
        if data.len() < 8 {
            bail!("AUDIO payload too short");
        }
        let seq = u32::from_be_bytes(data[0..4].try_into()?);
        let sample_pos = u32::from_be_bytes(data[4..8].try_into()?);
        let pcm_s16le = data[8..].to_vec();
        if pcm_s16le.len() % 2 != 0 {
            bail!("PCM s16le byte length must be even");
        }
        Ok(Self {
            seq,
            sample_pos,
            pcm_s16le,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoPayload {
    pub frame_id: u32,
    pub frag_index: u16,
    pub frag_count: u16,
    pub data: Vec<u8>,
}

impl VideoPayload {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + self.data.len());
        out.extend_from_slice(&self.frame_id.to_be_bytes());
        out.extend_from_slice(&self.frag_index.to_be_bytes());
        out.extend_from_slice(&self.frag_count.to_be_bytes());
        out.extend_from_slice(&self.data);
        out
    }

    pub fn decode(data: &[u8]) -> Result<Self> {
        if data.len() < 8 {
            bail!("VIDEO payload too short");
        }
        let frame_id = u32::from_be_bytes(data[0..4].try_into()?);
        let frag_index = u16::from_be_bytes(data[4..6].try_into()?);
        let frag_count = u16::from_be_bytes(data[6..8].try_into()?);
        if frag_count == 0 || frag_index >= frag_count {
            bail!("invalid video fragment index {frag_index}/{frag_count}");
        }
        Ok(Self {
            frame_id,
            frag_index,
            frag_count,
            data: data[8..].to_vec(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ControlCommand {
    SpeakerEnable = 1,
    MicEnable = 2,
    VideoEnable = 3,
    RequestKeyframe = 4,
    StatsReport = 5,
}

impl ControlCommand {
    pub fn from_u8(v: u8) -> Result<Self> {
        match v {
            1 => Ok(Self::SpeakerEnable),
            2 => Ok(Self::MicEnable),
            3 => Ok(Self::VideoEnable),
            4 => Ok(Self::RequestKeyframe),
            5 => Ok(Self::StatsReport),
            _ => bail!("unknown control command: {v}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlPayload {
    pub command: ControlCommand,
    pub arg: Vec<u8>,
}

impl ControlPayload {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(1 + self.arg.len());
        out.push(self.command as u8);
        out.extend_from_slice(&self.arg);
        out
    }

    pub fn decode(data: &[u8]) -> Result<Self> {
        if data.is_empty() {
            bail!("CONTROL payload empty");
        }
        Ok(Self {
            command: ControlCommand::from_u8(data[0])?,
            arg: data[1..].to_vec(),
        })
    }
}

pub fn encode_ping_pong(timestamp_ms: u64) -> [u8; 8] {
    timestamp_ms.to_be_bytes()
}

pub fn decode_ping_pong(data: &[u8]) -> Result<u64> {
    if data.len() != 8 {
        bail!("PING/PONG payload must be 8 bytes");
    }
    Ok(u64::from_be_bytes(data.try_into()?))
}

pub fn encode_ack(event_id: u32) -> [u8; 4] {
    event_id.to_be_bytes()
}

pub fn decode_ack(data: &[u8]) -> Result<u32> {
    if data.len() != 4 {
        bail!("ACK payload must be 4 bytes");
    }
    Ok(u32::from_be_bytes(data.try_into()?))
}
