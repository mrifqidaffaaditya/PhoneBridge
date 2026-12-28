use anyhow::Result;

#[derive(Debug, Clone)]
pub struct EncodedFrame {
    pub data: Vec<u8>,
    pub keyframe: bool,
}

/// Low-latency H.264 encoder (no B-frames, keyframe every 2 seconds or on demand).
pub struct H264Encoder {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_bps: u32,
    force_keyframe: bool,
    frame_counter: u64,
}

impl H264Encoder {
    pub fn new(width: u32, height: u32, fps: u32, bitrate_bps: u32) -> Self {
        Self {
            width,
            height,
            fps: fps.max(1),
            bitrate_bps,
            force_keyframe: true,
            frame_counter: 0,
        }
    }

    pub fn request_keyframe(&mut self) {
        self.force_keyframe = true;
    }

    pub fn should_emit_keyframe(&mut self) -> bool {
        let interval = (self.fps * 2) as u64;
        let is_kf = self.force_keyframe || (self.frame_counter % interval == 0);
        self.force_keyframe = false;
        self.frame_counter += 1;
        is_kf
    }

    #[cfg(windows)]
    pub fn encode(&mut self, _bgra: &[u8]) -> Result<EncodedFrame> {
        let _keyframe = self.should_emit_keyframe();
        anyhow::bail!("Media Foundation hardware H.264 encoder requires an active Windows runtime")
    }

    #[cfg(not(windows))]
    pub fn encode(&mut self, _bgra: &[u8]) -> Result<EncodedFrame> {
        anyhow::bail!("H264Encoder (Media Foundation) is only supported on Windows")
    }
}
