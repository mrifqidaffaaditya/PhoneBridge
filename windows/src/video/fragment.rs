use anyhow::{bail, Result};
use std::collections::HashMap;

use crate::net::packet::{VideoPayload, MAX_VIDEO_CHUNK_LEN};

/// Splits an encoded H.264 access unit into UDP-safe VideoPayload fragments.
pub fn fragment_frame(frame_id: u32, h264: &[u8]) -> Result<Vec<VideoPayload>> {
    if h264.is_empty() {
        bail!("cannot fragment empty video frame");
    }
    let count = (h264.len() + MAX_VIDEO_CHUNK_LEN - 1) / MAX_VIDEO_CHUNK_LEN;
    if count > u16::MAX as usize {
        bail!("video frame too large: {count} fragments");
    }
    let frag_count = count as u16;
    let mut out = Vec::with_capacity(count);
    for (idx, chunk) in h264.chunks(MAX_VIDEO_CHUNK_LEN).enumerate() {
        out.push(VideoPayload {
            frame_id,
            frag_index: idx as u16,
            frag_count,
            data: chunk.to_vec(),
        });
    }
    Ok(out)
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReassembleResult {
    Incomplete,
    Complete { frame_id: u32, data: Vec<u8> },
    DroppedRequestKeyframe { dropped_frame_id: u32 },
}

/// Reassembles H.264 frames. If a new frame arrives before the previous frame
/// finishes, drops the incomplete frame and signals a keyframe request.
#[derive(Debug, Default)]
pub struct FrameReassembler {
    current_frame: Option<u32>,
    expected_count: u16,
    parts: HashMap<u16, Vec<u8>>,
}

impl FrameReassembler {
    pub fn push(&mut self, frag: VideoPayload) -> ReassembleResult {
        if let Some(cur) = self.current_frame {
            if frag.frame_id < cur {
                return ReassembleResult::Incomplete;
            }
            if frag.frame_id > cur {
                let dropped = cur;
                self.current_frame = Some(frag.frame_id);
                self.expected_count = frag.frag_count;
                self.parts.clear();
                self.parts.insert(frag.frag_index, frag.data);
                if self.parts.len() == self.expected_count as usize {
                    let data = self.collect();
                    let frame_id = frag.frame_id;
                    self.reset();
                    return ReassembleResult::Complete { frame_id, data };
                }
                return ReassembleResult::DroppedRequestKeyframe {
                    dropped_frame_id: dropped,
                };
            }
        } else {
            self.current_frame = Some(frag.frame_id);
            self.expected_count = frag.frag_count;
            self.parts.clear();
        }

        self.parts.insert(frag.frag_index, frag.data);
        if self.parts.len() == self.expected_count as usize {
            let frame_id = frag.frame_id;
            let data = self.collect();
            self.reset();
            ReassembleResult::Complete { frame_id, data }
        } else {
            ReassembleResult::Incomplete
        }
    }

    fn collect(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for i in 0..self.expected_count {
            if let Some(chunk) = self.parts.get(&i) {
                out.extend_from_slice(chunk);
            }
        }
        out
    }

    pub fn reset(&mut self) {
        self.current_frame = None;
        self.expected_count = 0;
        self.parts.clear();
    }
}
