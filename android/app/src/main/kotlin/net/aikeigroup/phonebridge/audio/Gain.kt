package net.aikeigroup.phonebridge.audio

/**
 * Saturating volume booster (0% .. 300%) for little-endian 16-bit signed PCM.
 */
object Gain {
    const val DEFAULT_PERCENT = 100
    const val MAX_PERCENT = 300

    fun clampPercent(percent: Int): Int = percent.coerceIn(0, MAX_PERCENT)

    fun applyS16Le(pcm: ByteArray, gainPercent: Int): ByteArray {
        val gain = clampPercent(gainPercent)
        if (gain == 100) return pcm
        if (gain == 0) return ByteArray(pcm.size)

        val out = pcm.copyOf()
        var i = 0
        while (i + 1 < out.size) {
            val lo = out[i].toInt() and 0xFF
            val hi = out[i + 1].toInt() shl 8
            val sample = (hi or lo).toShort().toInt()
            val scaled = (sample * gain) / 100
            val clamped = scaled.coerceIn(Short.MIN_VALUE.toInt(), Short.MAX_VALUE.toInt())
            out[i] = (clamped and 0xFF).toByte()
            out[i + 1] = ((clamped ushr 8) and 0xFF).toByte()
            i += 2
        }
        return out
    }
}
