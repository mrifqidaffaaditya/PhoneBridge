package net.aikeigroup.phonebridge.audio

import java.util.TreeMap

/**
 * Adaptive jitter buffer (20 ms .. 80 ms target) for fixed-duration PCM frames.
 * Missing frames are replaced with silence.
 */
class JitterBuffer(
    private val frameMs: Int,
    private val frameBytes: Int,
) {
    var targetMs: Int = 20
        private set
    private val minMs = 20
    private val maxMs = 80
    private var nextSeq: Long? = null
    private val queue = TreeMap<Long, ByteArray>()
    var received: Long = 0
        private set
    var lost: Long = 0
        private set
    private var consecutiveGood = 0

    fun push(seq: Long, pcm: ByteArray) {
        val expected = nextSeq
        if (expected == null) {
            nextSeq = seq
        } else if (seq < expected) {
            return
        }
        queue[seq] = pcm
        received++
    }

    fun pop(): ByteArray {
        val expected = nextSeq ?: return ByteArray(frameBytes)
        nextSeq = expected + 1
        val frame = queue.remove(expected)
        return if (frame != null) {
            consecutiveGood++
            if (consecutiveGood >= 200 && targetMs > minMs) {
                targetMs = maxOf(minMs, targetMs - frameMs)
                consecutiveGood = 0
            }
            frame
        } else {
            lost++
            consecutiveGood = 0
            if (targetMs < maxMs) {
                targetMs = minOf(maxMs, targetMs + frameMs)
            }
            ByteArray(frameBytes)
        }
    }

    fun lossPercent(): Double {
        val total = received + lost
        return if (total == 0L) 0.0 else (lost.toDouble() * 100.0) / total.toDouble()
    }
}
