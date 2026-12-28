pub const DEFAULT_GAIN_PERCENT: u16 = 100;
pub const MAX_GAIN_PERCENT: u16 = 300;

pub fn clamp_gain(gain_percent: u16) -> u16 {
    gain_percent.min(MAX_GAIN_PERCENT)
}

/// Applies a saturating volume gain (0%..=300%) in-place to little-endian
/// 16-bit signed PCM audio samples.
pub fn apply_gain_s16le(pcm: &mut [u8], gain_percent: u16) {
    let gain = clamp_gain(gain_percent) as i32;
    if gain == 100 {
        return;
    }
    if gain == 0 {
        pcm.fill(0);
        return;
    }

    for chunk in pcm.chunks_exact_mut(2) {
        let sample = i16::from_le_bytes([chunk[0], chunk[1]]) as i32;
        let scaled = (sample * gain) / 100;
        let clamped = scaled.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        chunk.copy_from_slice(&clamped.to_le_bytes());
    }
}
