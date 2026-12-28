use std::collections::BTreeMap;

/// Adaptive jitter buffer (20 ms .. 80 ms target) for fixed-duration PCM frames.
/// Missing packets are replaced with silence.
pub struct JitterBuffer {
    frame_ms: usize,
    frame_bytes: usize,
    target_ms: usize,
    min_ms: usize,
    max_ms: usize,
    next_seq: Option<u32>,
    started: bool,
    queue: BTreeMap<u32, Vec<u8>>,
    received: u64,
    lost: u64,
    late_dropped: u64,
    consecutive_good: u32,
}

impl JitterBuffer {
    pub fn new(frame_ms: usize, frame_bytes: usize) -> Self {
        Self {
            frame_ms: frame_ms.max(1),
            frame_bytes,
            target_ms: 20,
            min_ms: 20,
            max_ms: 80,
            next_seq: None,
            started: false,
            queue: BTreeMap::new(),
            received: 0,
            lost: 0,
            late_dropped: 0,
            consecutive_good: 0,
        }
    }

    pub fn target_ms(&self) -> usize {
        self.target_ms
    }

    pub fn target_frames(&self) -> usize {
        (self.target_ms + self.frame_ms - 1) / self.frame_ms
    }

    pub fn buffered_frames(&self) -> usize {
        self.queue.len()
    }

    pub fn loss_permille(&self) -> u16 {
        let total = self.received + self.lost;
        if total == 0 {
            return 0;
        }
        ((self.lost * 1000) / total).min(1000) as u16
    }

    pub fn push(&mut self, seq: u32, pcm: Vec<u8>) {
        if let Some(expected) = self.next_seq {
            if (seq.wrapping_sub(expected) as i32) < 0 {
                self.late_dropped += 1;
                return;
            }
        } else {
            self.next_seq = Some(seq);
        }

        // Prevent unbounded memory growth on severe stall.
        let max_buffered = (self.max_ms / self.frame_ms).max(4) * 2;
        if self.queue.len() >= max_buffered {
            if let Some(&oldest) = self.queue.keys().next() {
                self.queue.remove(&oldest);
                self.next_seq = Some(oldest.wrapping_add(1));
                self.lost += 1;
            }
        }

        self.queue.insert(seq, pcm);
        self.received += 1;
    }

    pub fn pop(&mut self) -> Vec<u8> {
        let Some(expected) = self.next_seq else {
            return vec![0u8; self.frame_bytes];
        };

        // Wait until initial prefill reaches target depth before starting playback.
        if !self.started {
            if self.queue.len() < self.target_frames() {
                return vec![0u8; self.frame_bytes];
            }
            self.started = true;
        }

        self.next_seq = Some(expected.wrapping_add(1));
        if let Some(frame) = self.queue.remove(&expected) {
            self.consecutive_good += 1;
            if self.consecutive_good >= 200 && self.target_ms > self.min_ms {
                self.target_ms = (self.target_ms - self.frame_ms).max(self.min_ms);
                self.consecutive_good = 0;
            }
            frame
        } else {
            self.lost += 1;
            self.consecutive_good = 0;
            if self.target_ms < self.max_ms {
                self.target_ms = (self.target_ms + self.frame_ms).min(self.max_ms);
            }
            vec![0u8; self.frame_bytes]
        }
    }

    pub fn stats(&self) -> (u64, u64, u64, usize) {
        (self.received, self.lost, self.late_dropped, self.target_ms)
    }

    pub fn reset(&mut self) {
        self.next_seq = None;
        self.started = false;
        self.queue.clear();
        self.consecutive_good = 0;
    }
}
