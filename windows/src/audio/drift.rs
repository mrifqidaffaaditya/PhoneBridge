/// Clock-drift corrector that drops or duplicates one audio sample frame when
/// the buffer level drifts beyond hysteresis bounds around the target depth.
#[derive(Debug, Clone)]
pub struct DriftCorrector {
    channels: usize,
    target_frames: usize,
    hysteresis_frames: usize,
}

impl DriftCorrector {
    pub fn new(channels: usize, target_frames: usize, hysteresis_frames: usize) -> Self {
        Self {
            channels: channels.max(1),
            target_frames,
            hysteresis_frames: hysteresis_frames.max(1),
        }
    }

    pub fn adjust(&self, pcm_s16le: &[u8], buffered_frames: usize) -> Vec<u8> {
        let frame_size = self.channels * 2;
        if pcm_s16le.len() < frame_size * 2 || pcm_s16le.len() % frame_size != 0 {
            return pcm_s16le.to_vec();
        }

        if buffered_frames > self.target_frames + self.hysteresis_frames {
            // Buffer is growing: drop the last sample frame.
            pcm_s16le[..pcm_s16le.len() - frame_size].to_vec()
        } else if buffered_frames + self.hysteresis_frames < self.target_frames {
            // Buffer is draining: duplicate the last sample frame.
            let mut out = Vec::with_capacity(pcm_s16le.len() + frame_size);
            out.extend_from_slice(pcm_s16le);
            out.extend_from_slice(&pcm_s16le[pcm_s16le.len() - frame_size..]);
            out
        } else {
            pcm_s16le.to_vec()
        }
    }
}
